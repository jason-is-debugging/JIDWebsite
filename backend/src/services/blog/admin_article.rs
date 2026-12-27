//! 后台文章：列表、详情、创建、更新、删除、批量。
//!
//! ⚠️ **乐观并发**：更新走 `UPDATE ... WHERE id = ? AND revision = ?`，
//! 版本检查与写入原子化。版本不匹配 → `40005` + `409`。

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::blog::{BatchAction, Visibility};
use crate::repositories::sqlx::blog::common;

use super::admin_article_types::{
    BatchParams, CreateArticleParams, CreatedArticle, UpdateArticleParams,
};
use super::cover::resolve_article_cover;
use super::slug;
use super::types::*;
use super::{batch_too_large, content_modified, slug_conflict, BlogService, MAX_BATCH_ARTICLES};

impl BlogService {
    /// 后台文章列表。
    pub async fn admin_list_articles(
        &self,
        query: crate::repositories::sqlx::AdminArticleListQuery,
    ) -> AppResult<AdminArticleListResponse> {
        let repo = self.repo();
        let (articles, total) = repo.list_admin_articles(&query).await?;
        let items = self.to_briefs(&articles).await?;
        let counts = repo.visibility_counts().await?;

        Ok(AdminArticleListResponse {
            items,
            total,
            page: query.page,
            page_size: query.page_size,
            counts: VisibilityCountPayload {
                all: counts.all,
                public: counts.public,
                private: counts.private,
                draft: counts.draft,
            },
        })
    }

    /// 后台文章详情。
    pub async fn admin_article_detail(&self, id: i64) -> AppResult<AdminArticleDetail> {
        let article = self.require_article(id).await?;
        // ⚠️ 后台详情**不算相邻** —— 后台是编辑视图，不显示上/下一篇。
        //    用 `with_neighbors = false` 跳过那两次查询。
        let detail = self.to_article_detail(&article, None, false).await?;

        // 封面异常提示。后台要看到问题，访客看不到。
        let cover = resolve_article_cover(
            &self.pool,
            article.cover_node_id,
            article.cover_url.as_deref(),
        )
        .await?;

        Ok(AdminArticleDetail {
            article: detail,
            cover_warning: cover.warning,
        })
    }

    /// 创建文章。
    pub async fn create_article(&self, params: CreateArticleParams) -> AppResult<CreatedArticle> {
        let repo = self.repo();

        // 标题不能为空。
        let title = params.title.trim().to_string();
        if title.is_empty() {
            return Err(AppError::business_with(
                ErrorCode::ValidationFailed,
                "标题不能为空",
            ));
        }

        // ⚠️ **先校验引用的实体，再解析别名** ——
        // 顺序反了的话，一个"分类不存在 + 标题全是中文"的请求会先撞上
        // "无法从标题生成别名"，报一个跟真实原因无关的错误。
        // 实体校验的错误更具体、更可操作。

        // 分类必须存在。
        if let Some(cat) = params.category_id {
            if repo.find_category(cat).await?.is_none() {
                return Err(AppError::business(ErrorCode::CategoryNotFound));
            }
        }

        // 标签必须存在。**写库之前校验** —— 不靠 FK 报错。
        let tag_ids = self.validate_tag_ids(&params.tag_ids).await?;
        let warnings = self.tag_name_warnings(&tag_ids).await;

        // 别名：手填就校验（**冲突时报错，不自动改写**），自动生成就加后缀。
        let resolved_slug = match &params.slug {
            Some(manual) => {
                let validated = slug::validate_manual(manual)?;
                if repo.find_article_by_slug(&validated).await?.is_some() {
                    return Err(slug_conflict("文章", &validated));
                }
                validated
            }
            None => {
                let base = slug::auto_generate(&title).ok_or_else(|| {
                    AppError::business_with(
                        ErrorCode::ValidationFailed,
                        "无法从标题生成别名，请手动指定一个",
                    )
                })?;
                slug::find_available_auto_slug(&repo, &base).await?
            }
        };

        // 摘要：没填就从正文自动截取。
        let summary = match params.summary.as_deref().map(str::trim) {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => crate::models::blog::summary::auto_extract(&params.content_md),
        };

        // 首次公开就写发布时间。
        let published_at = if params.visibility.is_public() {
            Some(chrono::Utc::now())
        } else {
            None
        };

        let new = crate::repositories::sqlx::NewArticle {
            title,
            slug: resolved_slug.clone(),
            summary,
            content_md: params.content_md.clone(),
            cover_node_id: params.cover_node_id,
            cover_url: params.cover_url.clone(),
            category_id: params.category_id,
            visibility: params.visibility,
            is_top: params.is_top,
            source: params.source,
            published_at,
        };

        let id = repo.insert_article(&new).await?;

        self.media_ref
            .sync_article(
                id,
                &params.content_md,
                params.cover_node_id,
                params.cover_url.as_deref(),
            )
            .await?;

        // 同步标签集合。
        if !tag_ids.is_empty() {
            common::sync_article_tags(&self.pool, id, &tag_ids).await?;
        }

        let revision = repo.current_revision(id).await?.unwrap_or(1);

        Ok(CreatedArticle {
            id,
            slug: resolved_slug,
            revision,
            warnings,
        })
    }

    /// 更新文章（乐观并发）。
    pub async fn update_article(
        &self,
        id: i64,
        params: UpdateArticleParams,
    ) -> AppResult<AdminArticleDetail> {
        let repo = self.repo();
        let existing = self.require_article(id).await?;

        let title = params.title.trim().to_string();
        if title.is_empty() {
            return Err(AppError::business_with(
                ErrorCode::ValidationFailed,
                "标题不能为空",
            ));
        }

        // ⚠️ **先校验引用的实体，再解析别名** —— 同创建路径的理由。
        // 分类必须存在。
        if let Some(cat) = params.category_id {
            if repo.find_category(cat).await?.is_none() {
                return Err(AppError::business(ErrorCode::CategoryNotFound));
            }
        }

        // 标签必须存在。
        let tag_ids = match &params.tag_ids {
            Some(ids) => Some(self.validate_tag_ids(ids).await?),
            None => None,
        };

        // 别名：手填就校验并查重（**冲突时报错，不自动改写**）。
        // 没手填就保持原样 —— 更新时不该偷偷换地址。
        let resolved_slug = match &params.slug {
            Some(manual) => {
                let validated = slug::validate_manual(manual)?;
                if let Some(found) = repo.find_article_by_slug(&validated).await? {
                    if found.id != id {
                        return Err(slug_conflict("文章", &validated));
                    }
                }
                validated
            }
            None => existing.slug.clone(),
        };

        // 摘要：显式传了就用，没传保持原样。
        // ⚠️ **不自动重算** —— 自动重算会在管理员只改了正文时覆盖手写的摘要。
        let summary = match params.summary.as_deref().map(str::trim) {
            Some(s) => s.to_string(),
            None => existing.summary.clone(),
        };

        // 发布时间：**首次公开才写**。从公开退回草稿 / 私有时**保留**原值。
        let published_at = match (existing.visibility, params.visibility) {
            (Visibility::Public, _) => existing.published_at,
            (_, Visibility::Public) => Some(chrono::Utc::now()),
            _ => existing.published_at,
        };

        let update = crate::repositories::sqlx::UpdateArticle {
            title,
            slug: resolved_slug,
            summary,
            content_md: params.content_md.clone(),
            cover_node_id: params.cover_node_id,
            cover_url: params.cover_url.clone(),
            category_id: params.category_id,
            visibility: params.visibility,
            is_top: params.is_top,
            published_at,
        };

        let result = repo.update_article(id, params.revision, &update).await?;

        let article = match result {
            Ok(article) => article,
            Err(conflict) => {
                return Err(content_modified(conflict.expected, conflict.current));
            }
        };

        // 同步标签集合。
        if let Some(ids) = tag_ids {
            common::sync_article_tags(&self.pool, id, &ids).await?;
        }

        self.media_ref
            .sync_article(
                id,
                &article.content_md,
                article.cover_node_id,
                article.cover_url.as_deref(),
            )
            .await?;

        let cover = resolve_article_cover(
            &self.pool,
            article.cover_node_id,
            article.cover_url.as_deref(),
        )
        .await?;

        Ok(AdminArticleDetail {
            // 后台详情不查相邻 —— 编辑视图用不上，少两次数据库往返。
            article: self.to_article_detail(&article, None, false).await?,
            cover_warning: cover.warning,
        })
    }

    /// 删除文章。
    pub async fn delete_article(&self, id: i64) -> AppResult<OperationResult> {
        let repo = self.repo();

        // 先确认存在 —— 不存在报 404，不返回"成功"。
        self.require_article(id).await?;

        let deleted = repo.delete_article(id).await?;
        if deleted {
            self.media_ref().remove_article(id).await?;
        }
        Ok(OperationResult {
            success: deleted,
            affected: if deleted { 1 } else { 0 },
            message: None,
        })
    }

    /// 批量操作。
    ///
    /// **所有写路径都 `revision + 1`**（含可见性流转、置顶、批量）——
    /// 乐观并发只有在所有写路径都递增时才有效。
    pub async fn batch_articles(&self, params: BatchParams) -> AppResult<BatchResult> {
        // 超限明确报错，不截断。
        if params.article_ids.len() > MAX_BATCH_ARTICLES {
            return Err(batch_too_large(params.article_ids.len()));
        }

        if params.article_ids.is_empty() {
            return Ok(BatchResult {
                success: true,
                affected: 0,
                requested: 0,
                missing_ids: Vec::new(),
            });
        }

        let repo = self.repo();

        // 查哪些存在 —— 不存在的报出来，让管理员知道。
        let existing = repo.existing_article_ids(&params.article_ids).await?;
        let missing: Vec<i64> = params
            .article_ids
            .iter()
            .copied()
            .filter(|id| !existing.contains(id))
            .collect();

        if existing.is_empty() {
            return Ok(BatchResult {
                success: true,
                affected: 0,
                requested: params.article_ids.len() as i64,
                missing_ids: missing,
            });
        }

        let affected = match params.action {
            BatchAction::Delete => {
                let affected = repo.delete_articles(&existing).await?;
                for id in &existing {
                    self.media_ref().remove_article(*id).await?;
                }
                affected
            }
            BatchAction::SetVisibility => {
                let visibility = params.visibility.ok_or_else(|| {
                    AppError::business_with(ErrorCode::ValidationFailed, "缺少目标可见性")
                })?;
                let updated = repo.batch_set_visibility(&existing, visibility).await?;
                updated.len() as i64
            }
            BatchAction::SetCategory => {
                // 目标分类必须存在（`None` = 置为未分类，不校验）。
                if let Some(cat) = params.category_id {
                    if repo.find_category(cat).await?.is_none() {
                        return Err(AppError::business(ErrorCode::CategoryNotFound));
                    }
                }
                repo.batch_set_category(&existing, params.category_id)
                    .await?
            }
            BatchAction::SetTags => {
                let ids = params.tag_ids.clone().unwrap_or_default();
                let validated = self.validate_tag_ids(&ids).await?;
                let mut count = 0i64;
                for id in &existing {
                    common::sync_article_tags(&self.pool, *id, &validated).await?;
                    count += 1;
                }
                count
            }
        };

        Ok(BatchResult {
            success: true,
            affected,
            requested: params.article_ids.len() as i64,
            missing_ids: missing,
        })
    }
}
