//! 访客侧读取：列表、详情、分类、标签、检索、相邻文章。
//!
//! **不可见资源按"不存在"处理** —— 私有 / 草稿文章对访客一律 404。
//! 可见性过滤在 SQL 层完成。

use crate::error::AppResult;
use crate::models::blog::{
    Article, ArticleSort, CategoryId, TagId, TagMatchMode, Visibility,
};
use crate::repositories::sqlx::blog::common;

use super::cover::resolve_article_cover;
use super::types::*;
use super::{article_not_visible, BlogService};

/// 访客侧列表的查询参数。
#[derive(Debug, Clone)]
pub struct GuestListParams {
    pub page: i64,
    pub page_size: i64,
    pub category_slug: Option<String>,
    pub tag_slugs: Vec<String>,
    pub tag_mode: TagMatchMode,
    pub sort: ArticleSort,
}

/// 访客侧检索的参数。
#[derive(Debug, Clone)]
pub struct GuestSearchParams {
    pub keyword: String,
    pub page: i64,
    pub page_size: i64,
    pub category_slug: Option<String>,
    pub tag_slugs: Vec<String>,
    pub tag_mode: TagMatchMode,
    pub sort: ArticleSort,
}

impl BlogService {
    /// 访客侧文章列表。
    pub async fn guest_list_articles(
        &self,
        params: GuestListParams,
    ) -> AppResult<ArticleListResponse> {
        let repo = self.repo();

        // 标签 slug → ID。**先查 ID 再匹配** —— AND 模式要重复匹配多次。
        let tag_ids = common::tag_ids_by_slugs(&self.pool, &params.tag_slugs).await;

        let query = crate::repositories::sqlx::ArticleListQuery {
            page: params.page,
            page_size: params.page_size,
            category_slug: params.category_slug.clone(),
            tag_ids,
            tag_mode: params.tag_mode,
            sort: params.sort,
        };

        let (articles, total) = repo.list_public_articles(&query).await?;
        let items = self.to_briefs(&articles).await?;

        Ok(ArticleListResponse {
            items,
            total,
            page: params.page,
            page_size: params.page_size,
        })
    }

    /// 访客侧文章详情（按 ID 或 slug）。
    ///
    /// **私有 / 草稿 / 不存在 → 全部 404**，错误文案完全一样。
    ///
    /// `category_slug` 不为空时，相邻文章只在**该分类内**找
    /// （从分类筛选页进详情页的场景）。为空时按文章自身的分类找。
    pub async fn guest_article_detail(
        &self,
        id_or_slug: &str,
        category_slug: Option<&str>,
    ) -> AppResult<ArticleDetail> {
        let repo = self.repo();

        // 纯数字按 ID 查，否则按 slug 查。
        let found = if is_all_digits(id_or_slug) {
            let id: i64 = id_or_slug.parse().map_err(|_| article_not_visible())?;
            repo.find_public_article_by_id(id).await?
        } else {
            repo.find_public_article_by_slug(id_or_slug).await?
        };

        let article = found.ok_or_else(article_not_visible)?;
        self.to_article_detail(&article, category_slug, true).await
    }

    /// 访客侧分类列表（含公开文章数）。
    ///
    /// **0 篇的分类也要返回** —— 分类是导航结构（数据模型 §4.2.3）。
    pub async fn guest_categories(&self) -> AppResult<CategoryListResponse> {
        let repo = self.repo();
        let rows = repo.list_categories_with_counts().await?;

        let mut items = Vec::with_capacity(rows.len());
        for row in &rows {
            let cover = resolve_article_cover(
                &self.pool,
                row.category.cover_node_id,
                None,
            )
            .await?;

            items.push(CategoryBrief {
                id: row.category.id,
                name: row.category.name.clone(),
                slug: row.category.slug.clone(),
                description: row.category.description.clone(),
                sort_order: row.category.sort_order,
                cover_url: cover.cover_url,
                cover_node_id: row.category.cover_node_id,
                article_count: row.article_count,
                article_count_all: None,
            });
        }

        let total = items.len() as i64;
        Ok(CategoryListResponse { items, total })
    }

    /// 访客侧标签云（含公开文章数）。
    ///
    /// **0 篇的标签不返回** —— 标签是话题聚合，0 篇对访客没意义。
    pub async fn guest_tag_cloud(&self) -> AppResult<TagCloudResponse> {
        let repo = self.repo();
        let rows = repo.list_tags_with_counts().await?;
        let total = repo.count_public_tags().await?;

        let items = rows
            .into_iter()
            .map(|row| TagBrief {
                id: row.tag.id,
                name: row.tag.name.clone(),
                slug: row.tag.slug.clone(),
                color: row.tag.color,
                article_count: row.article_count,
                article_count_all: None,
            })
            .collect();

        Ok(TagCloudResponse { items, total })
    }

    /// 上一篇 / 下一篇。
    ///
    /// ⚠️ **相邻查询用 `(published_at, id)` 的字典序** ——
    /// 只按 `published_at` 比的话，同一秒发布的两篇文章会互相看不见。
    pub async fn guest_neighbor_articles(
        &self,
        id_or_slug: &str,
        category_slug: Option<String>,
    ) -> AppResult<NeighborArticles> {
        let repo = self.repo();

        let found = if is_all_digits(id_or_slug) {
            let id: i64 = id_or_slug.parse().map_err(|_| article_not_visible())?;
            repo.find_public_article_by_id(id).await?
        } else {
            repo.find_public_article_by_slug(id_or_slug).await?
        };

        let article = found.ok_or_else(article_not_visible)?;

        let neighbors = self.neighbors_of(&article, category_slug.as_deref()).await?;
        Ok(neighbors)
    }

    // ---- 内部转换 ----

    /// 文章列表 → 摘要列表。
    ///
    /// 分类信息与标签**批量查** —— 逐篇查会变成 N+1 查询。
    pub(crate) async fn to_briefs(&self, articles: &[Article]) -> AppResult<Vec<ArticleBrief>> {
        if articles.is_empty() {
            return Ok(Vec::new());
        }

        let repo = self.repo();
        let ids: Vec<i64> = articles.iter().map(|a| a.id).collect();
        let tag_map = common::tags_for_articles(&self.pool, &ids).await;

        // 分类信息批量查。
        let category_ids: Vec<CategoryId> = articles
            .iter()
            .filter_map(|a| a.category_id)
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
        let mut category_map: std::collections::HashMap<CategoryId, (String, String)> =
            std::collections::HashMap::new();
        for id in &category_ids {
            if let Some(c) = repo.find_category(*id).await? {
                category_map.insert(c.id, (c.name, c.slug));
            }
        }

        let mut out = Vec::with_capacity(articles.len());
        for article in articles {
            // 封面逐篇解析 —— 封面要查网盘节点的可见性，
            // 批量查的收益不大（每篇只查一次节点）。
            let cover = resolve_article_cover(
                &self.pool,
                article.cover_node_id,
                article.cover_url.as_deref(),
            )
            .await?;

            let tags = tag_map
                .iter()
                .find(|(id, _)| *id == article.id)
                .map(|(_, tags)| tags.clone())
                .unwrap_or_default();

            let category = article
                .category_id
                .and_then(|cid| category_map.get(&cid).cloned())
                .map(|(name, slug)| CategoryRef {
                    id: article.category_id.unwrap_or_default(),
                    name,
                    slug,
                });

            out.push(ArticleBrief {
                id: article.id,
                title: article.title.clone(),
                slug: article.slug.clone(),
                summary: article.summary.clone(),
                cover_url: cover.cover_url,
                cover_node_id: article.cover_node_id,
                category,
                tags: tags
                    .into_iter()
                    .map(|t| TagBrief {
                        id: t.id,
                        name: t.name,
                        slug: t.slug,
                        color: t.color,
                        article_count: 0,
                        article_count_all: None,
                    })
                    .collect(),
                visibility: article.visibility,
                is_top: article.is_top,
                view_count: article.view_count,
                published_at: article.published_at,
                created_at: article.created_at,
                updated_at: article.updated_at,
            });
        }

        Ok(out)
    }

    /// 文章 → 详情。
    ///
    /// ⚠️ **带 prev / next**（契约 B-47）—— 相邻信息放在详情响应里，
    ///    少一次往返。独立的 `/neighbors` 接口仍然保留（前端可能需要刷新相邻）。
    ///
    /// `category_slug` 不为空时，相邻只在**该分类内**找；
    /// 为空时按文章自身的分类找（无分类的则是全局相邻）。
    ///
    /// `with_neighbors = false` 时**跳过相邻查询** —— 后台详情用不上，
    /// 少两次数据库往返。
    pub(crate) async fn to_article_detail(
        &self,
        article: &Article,
        category_slug: Option<&str>,
        with_neighbors: bool,
    ) -> AppResult<ArticleDetail> {
        let repo = self.repo();
        let cover = resolve_article_cover(
            &self.pool,
            article.cover_node_id,
            article.cover_url.as_deref(),
        )
        .await?;

        let tags = common::tags_for_articles(&self.pool, &[article.id]).await;
        let tags = tags
            .into_iter()
            .next()
            .map(|(_, t)| t)
            .unwrap_or_default();

        let category = match article.category_id {
            Some(cid) => repo.find_category(cid).await?.map(|c| CategoryRef {
                id: c.id,
                name: c.name,
                slug: c.slug,
            }),
            None => None,
        };

        let neighbors = if with_neighbors {
            self.neighbors_of(article, category_slug).await?
        } else {
            NeighborArticles {
                prev: None,
                next: None,
            }
        };

        Ok(ArticleDetail {
            id: article.id,
            title: article.title.clone(),
            slug: article.slug.clone(),
            summary: article.summary.clone(),
            content_md: article.content_md.clone(),
            cover_url: cover.cover_url,
            cover_node_id: article.cover_node_id,
            cover_external_url: article.cover_url.clone(),
            category,
            tags: tags
                .into_iter()
                .map(|t| TagBrief {
                    id: t.id,
                    name: t.name,
                    slug: t.slug,
                    color: t.color,
                    article_count: 0,
                    article_count_all: None,
                })
                .collect(),
            visibility: article.visibility,
            is_top: article.is_top,
            view_count: article.view_count,
            word_count: crate::models::blog::word_count::count(&article.content_md),
            reading_minutes: crate::models::blog::word_count::reading_minutes(&article.content_md),
            revision: article.revision,
            published_at: article.published_at,
            created_at: article.created_at,
            updated_at: article.updated_at,
            prev: neighbors.prev,
            next: neighbors.next,
        })
    }

    /// 取相邻文章。
    ///
    /// 抽出来是因为详情接口与 `/neighbors` 接口要用**同一套**逻辑 ——
    /// 两处各写一份，迟早会算出不同的结果。
    ///
    /// `category_slug` 不为空时只在该分类内找；为空时按文章自身的分类找
    /// （文章本身无分类 → 全局相邻）。
    async fn neighbors_of(
        &self,
        article: &Article,
        category_slug: Option<&str>,
    ) -> AppResult<NeighborArticles> {
        let repo = self.repo();

        // 草稿 / 未公开的文章没有 `published_at` —— 没有相邻可查。
        let Some(published_at) = article.published_at else {
            return Ok(NeighborArticles {
                prev: None,
                next: None,
            });
        };
        let published_str = crate::db::time::format_timestamp(published_at);

        // 分类限定：只在指定分类内找相邻。
        //
        // ⚠️ **显式给了 category 但这个分类不存在 → 没有相邻**，
        //    不能回退成全局相邻。
        //
        //    理由：调用方明确说了「我要同分类的邻居」。
        //    分类不存在时回退成全局相邻 = 静默忽略调用方的限定，
        //    前端会显示一个用户没要求的「上一篇」。
        //
        //    这与 B-45（未知分类返回空列表而不是 404）是同一个口径。
        let category_id = match category_slug {
            Some(slug) => match repo.find_category_by_slug(slug).await? {
                Some(c) => Some(c.id),
                None => {
                    return Ok(NeighborArticles {
                        prev: None,
                        next: None,
                    })
                }
            },
            None => article.category_id,
        };

        let prev = repo
            .find_prev_article(&published_str, article.id, category_id, false)
            .await?;
        let next = repo
            .find_next_article(&published_str, article.id, category_id, false)
            .await?;

        Ok(NeighborArticles {
            prev: prev.map(|n| ArticleNeighborBrief {
                id: n.id,
                title: n.title,
                slug: n.slug,
            }),
            next: next.map(|n| ArticleNeighborBrief {
                id: n.id,
                title: n.title,
                slug: n.slug,
            }),
        })
    }
}

/// 判断字符串是否全数字。
fn is_all_digits(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|c| c.is_ascii_digit())
}

/// 可见性是不是公开。给 handler 判断用。
pub fn is_public(visibility: Visibility) -> bool {
    visibility.is_public()
}

/// 标签 ID 列表的类型别名，给 handler 用。
pub type TagIdList = Vec<TagId>;
