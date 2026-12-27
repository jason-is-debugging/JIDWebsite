//! 访客侧检索。
//!
//! 拆出来单独放 —— 检索要同时处理 FTS5 与 LIKE 两条路径，
//! 加上关键词 / 分类 / 标签的组合过滤，是访客侧最复杂的一块。

use crate::error::AppResult;
use crate::services::blog::types::SearchResponse;

use crate::repositories::sqlx::blog::common;

use super::guest::GuestSearchParams;
use super::BlogService;

impl BlogService {
    /// 访客侧检索。
    ///
    /// **按 FTS5 可用性自动切模式**，响应里带 `search_mode`。
    pub async fn guest_search(&self, params: GuestSearchParams) -> AppResult<SearchResponse> {
        let repo = self.repo();
        let tag_ids = common::tag_ids_by_slugs(&self.pool, &params.tag_slugs).await;

        let query = crate::repositories::sqlx::SearchQuery {
            keyword: params.keyword.clone(),
            page: params.page,
            page_size: params.page_size,
            category_slug: params.category_slug.clone(),
            tag_ids,
            tag_mode: params.tag_mode,
            sort: params.sort,
        };

        let (articles, total) = if self.fts_available() {
            let keywords = common::split_keywords(&params.keyword);
            let fts = common::fts_query(&keywords);
            if fts.is_empty() {
                // 关键词全是空白 → 当作无关键词搜索，退回列表。
                repo.list_public_articles(&crate::repositories::sqlx::ArticleListQuery {
                    page: params.page,
                    page_size: params.page_size,
                    category_slug: params.category_slug.clone(),
                    tag_ids: query.tag_ids.clone(),
                    tag_mode: params.tag_mode,
                    sort: params.sort,
                })
                .await?
            } else {
                repo.search_fts(&query, &fts).await?
            }
        } else {
            let keywords = common::split_keywords(&params.keyword);
            if keywords.is_empty() {
                repo.list_public_articles(&crate::repositories::sqlx::ArticleListQuery {
                    page: params.page,
                    page_size: params.page_size,
                    category_slug: params.category_slug.clone(),
                    tag_ids: query.tag_ids.clone(),
                    tag_mode: params.tag_mode,
                    sort: params.sort,
                })
                .await?
            } else {
                repo.search_like(&query, &keywords).await?
            }
        };

        let items = self.to_briefs(&articles).await?;

        Ok(SearchResponse {
            items,
            total,
            page: params.page,
            page_size: params.page_size,
            search_mode: self.search_mode().as_str().to_string(),
            keyword: params.keyword,
        })
    }
}
