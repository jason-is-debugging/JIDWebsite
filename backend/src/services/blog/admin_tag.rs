//! 后台标签：CRUD 与删除策略。
//!
//! 拆出来单独放 —— 标签的规则与分类差得多：
//! **同名标签只警告不报错**（需求 J-27），删除默认只解绑。

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::blog::{TagColor, TagDeleteStrategy};

use super::admin_taxonomy::PREVIEW_LIMIT;
use super::slug;
use super::types::*;
use super::BlogService;

/// 标签创建的入参。
#[derive(Debug, Clone)]
pub struct CreateTagParams {
    pub name: String,
    /// 手填别名。`None` = 自动生成。
    pub slug: Option<String>,
    pub color: TagColor,
}

/// 标签更新的入参。
#[derive(Debug, Clone)]
pub struct UpdateTagParams {
    pub name: String,
    /// 手填别名。`None` = 保持原样。
    pub slug: Option<String>,
    pub color: TagColor,
}

/// 创建标签的结果。
#[derive(Debug, Clone)]
pub struct CreatedTag {
    pub id: i64,
    pub slug: String,
    /// 警告（如同名标签）。不阻断操作。
    pub warnings: Vec<String>,
}

impl BlogService {
    // ---- 标签 ----

    /// 后台标签列表（含全部可见性文章数，**包含 0 篇的标签**）。
    pub async fn admin_tags(&self) -> AppResult<AdminTagListResponse> {
        let repo = self.repo();
        let rows = repo.list_admin_tags_with_counts().await?;

        let items: Vec<TagBrief> = rows
            .into_iter()
            .map(|row| TagBrief {
                id: row.tag.id,
                name: row.tag.name.clone(),
                slug: row.tag.slug.clone(),
                color: row.tag.color,
                article_count: row.article_count,
                article_count_all: Some(row.article_count_all),
            })
            .collect();

        let total = items.len() as i64;
        Ok(AdminTagListResponse { items, total })
    }

    /// 创建标签。
    pub async fn create_tag(&self, params: CreateTagParams) -> AppResult<CreatedTag> {
        let repo = self.repo();

        let name = params.name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::business_with(
                ErrorCode::ValidationFailed,
                "标签名称不能为空",
            ));
        }

        // ⚠️ **同名标签不报错，只警告**（需求 J-27 / 冲突记录 C-04）。
        let warnings = self.tag_name_warnings_for_new(&name).await;

        let resolved_slug = match &params.slug {
            Some(manual) => {
                let validated = slug::validate_taxonomy_slug(manual)?;
                if repo.find_tag_by_slug(&validated).await?.is_some() {
                    return Err(super::slug_conflict("标签", &validated));
                }
                validated
            }
            None => {
                let base = crate::models::blog::slug::generate(&name).ok_or_else(|| {
                    AppError::business_with(
                        ErrorCode::ValidationFailed,
                        "无法从名称生成别名，请手动指定一个",
                    )
                })?;
                slug::find_available_tag_slug(&repo, &base).await?
            }
        };

        let new = crate::repositories::sqlx::NewTag {
            name,
            slug: resolved_slug.clone(),
            color: params.color,
        };

        let id = repo.insert_tag(&new).await?;

        Ok(CreatedTag {
            id,
            slug: resolved_slug,
            warnings,
        })
    }

    /// 更新标签。
    pub async fn update_tag(&self, id: i64, params: UpdateTagParams) -> AppResult<TagBrief> {
        let repo = self.repo();
        let existing = self.require_tag(id).await?;

        let name = params.name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::business_with(
                ErrorCode::ValidationFailed,
                "标签名称不能为空",
            ));
        }

        let resolved_slug = match &params.slug {
            Some(manual) => {
                let validated = slug::validate_taxonomy_slug(manual)?;
                if let Some(found) = repo.find_tag_by_slug(&validated).await? {
                    if found.id != id {
                        return Err(super::slug_conflict("标签", &validated));
                    }
                }
                validated
            }
            None => existing.slug.clone(),
        };

        let update = crate::repositories::sqlx::UpdateTag {
            name,
            slug: resolved_slug,
            color: params.color,
        };

        repo.update_tag(id, &update).await?;

        let tag = self.require_tag(id).await?;
        let (public_count, all_count) = repo.count_articles_in_tag(id).await?;

        Ok(TagBrief {
            id: tag.id,
            name: tag.name,
            slug: tag.slug,
            color: tag.color,
            article_count: public_count,
            article_count_all: Some(all_count),
        })
    }

    /// 删除标签的影响预检。
    pub async fn preview_tag_delete(&self, id: i64) -> AppResult<TagDeletePreview> {
        let repo = self.repo();
        let tag = self.require_tag(id).await?;

        let (public_count, all_count) = repo.count_articles_in_tag(id).await?;
        let rows = repo.list_articles_in_tag(id, PREVIEW_LIMIT).await?;

        Ok(TagDeletePreview {
            tag: TagBrief {
                id: tag.id,
                name: tag.name.clone(),
                slug: tag.slug.clone(),
                color: tag.color,
                article_count: public_count,
                article_count_all: Some(all_count),
            },
            affected_articles: all_count,
            articles: rows
                .into_iter()
                .map(|(id, title, visibility)| AffectedArticle {
                    id,
                    title,
                    visibility,
                })
                .collect(),
            strategies: vec![
                DeleteStrategyOption {
                    value: "unbind".to_string(),
                    label: "只解绑标签，文章保留".to_string(),
                },
                DeleteStrategyOption {
                    value: "delete_articles".to_string(),
                    label: "连文章一起删".to_string(),
                },
            ],
        })
    }

    /// 删除标签。
    ///
    /// ⚠️ **`unbind` 策略只解绑** —— 文章本身完全不受影响。
    /// `article_tag` 的 FK 是 `ON DELETE CASCADE`，删标签行时关联行自动消失。
    pub async fn delete_tag(
        &self,
        id: i64,
        strategy: TagDeleteStrategy,
    ) -> AppResult<TagDeleteResult> {
        let tag = self.require_tag(id).await?;

        let mut tx = self.pool.begin().await?;

        // 每个分支返回 (解绑的文章数, 删除的文章数)。
        let (unbound, deleted) = match strategy {
            TagDeleteStrategy::Unbind => {
                // 显式解绑，让计数准确。
                let result = sqlx::query("DELETE FROM article_tag WHERE tag_id = ?")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                (result.rows_affected() as i64, 0)
            }
            TagDeleteStrategy::DeleteArticles => {
                // 先删带这个标签的文章。
                let result = sqlx::query(
                "DELETE FROM article WHERE id IN (SELECT post_id FROM article_tag WHERE tag_id = ?)",
            )
            .bind(id)
            .execute(&mut *tx)
            .await?;
                let count = result.rows_affected() as i64;
                (count, count)
            }
        };

        let deleted_tag = sqlx::query("DELETE FROM tag WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;

        Ok(TagDeleteResult {
            success: deleted_tag.rows_affected() > 0,
            tag_id: tag.id,
            unbound_articles: unbound,
            deleted_articles: deleted,
            strategy: strategy.as_str().to_string(),
        })
    }
}
