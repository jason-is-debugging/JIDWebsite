//! 后台分类与标签：CRUD + 影响预检 + 删除策略。
//!
//! ⚠️ **删除分类的三种策略必须显式实现**（冲突记录 C-08 / 数据模型 §三）：
//!
//! | 策略 | 必须显式做的事 |
//! | --- | --- |
//! | `migrate` | `UPDATE article SET category_id = :target WHERE category_id = :old` |
//! | `uncategorize` | `UPDATE article SET category_id = NULL WHERE category_id = :old` |
//! | `delete_articles` | `DELETE FROM article WHERE category_id = :old` |
//!
//! 然后才 `DELETE FROM category WHERE id = :old`。
//!
//! **`ON DELETE SET NULL` 只是兜底安全网** —— 只执行 `DELETE FROM category`
//! 会让 FK 把所有文章统一置空，"迁移"就失效了。

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::blog::CategoryDeleteStrategy;

use super::cover::resolve_article_cover;
use super::slug;
use super::admin_category_types::{
    CreateCategoryParams, CreatedCategory, UpdateCategoryParams,
};
use super::types::*;
use super::BlogService;

/// 影响预检里最多列出的文章数。
///
/// 超出的部分只给计数 —— 几百篇文章全列出来对管理员也没用。
pub(super) const PREVIEW_LIMIT: i64 = 20;

impl BlogService {
    // ---- 分类 ----

    /// 后台分类列表（含全部可见性文章数）。
    pub async fn admin_categories(&self) -> AppResult<AdminCategoryListResponse> {
        let repo = self.repo();
        let rows = repo.list_admin_categories_with_counts().await?;

        let mut items = Vec::with_capacity(rows.len());
        for row in &rows {
            let cover = resolve_article_cover(&self.pool, row.category.cover_node_id, None).await?;
            items.push(CategoryBrief {
                id: row.category.id,
                name: row.category.name.clone(),
                slug: row.category.slug.clone(),
                description: row.category.description.clone(),
                sort_order: row.category.sort_order,
                cover_url: cover.cover_url,
                cover_node_id: row.category.cover_node_id,
                article_count: row.article_count,
                article_count_all: Some(row.article_count_all),
            });
        }

        let total = items.len() as i64;
        Ok(AdminCategoryListResponse { items, total })
    }

    /// 创建分类。
    pub async fn create_category(
        &self,
        params: CreateCategoryParams,
    ) -> AppResult<CreatedCategory> {
        let repo = self.repo();

        let name = params.name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::business_with(
                ErrorCode::ValidationFailed,
                "分类名称不能为空",
            ));
        }

        // **分类名唯一**（需求 J-29）—— 同名分类会让筛选体验混乱。
        // 与 slug 冲突是**两件事**，分开报。
        if repo.find_category_by_name(&name).await?.is_some() {
            return Err(super::category_name_conflict(&name));
        }

        let resolved_slug = match &params.slug {
            Some(manual) => {
                let validated = slug::validate_taxonomy_slug(manual)?;
                if repo.find_category_by_slug(&validated).await?.is_some() {
                    return Err(super::slug_conflict("分类", &validated));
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
                slug::find_available_category_slug(&repo, &base).await?
            }
        };

        let new = crate::repositories::sqlx::NewCategory {
            name,
            slug: resolved_slug.clone(),
            description: params.description.clone(),
            sort_order: params.sort_order,
            cover_node_id: params.cover_node_id,
        };

        let id = repo.insert_category(&new).await?;

        Ok(CreatedCategory {
            id,
            slug: resolved_slug,
        })
    }

    /// 更新分类。
    pub async fn update_category(
        &self,
        id: i64,
        params: UpdateCategoryParams,
    ) -> AppResult<AdminCategoryDetail> {
        let repo = self.repo();
        let existing = self.require_category(id).await?;

        let name = params.name.trim().to_string();
        if name.is_empty() {
            return Err(AppError::business_with(
                ErrorCode::ValidationFailed,
                "分类名称不能为空",
            ));
        }

        // 改名时查重 —— 自己不改名时不算冲突。
        if name != existing.name {
            if let Some(found) = repo.find_category_by_name(&name).await? {
                if found.id != id {
                    return Err(super::category_name_conflict(&name));
                }
            }
        }

        let resolved_slug = match &params.slug {
            Some(manual) => {
                let validated = slug::validate_taxonomy_slug(manual)?;
                if let Some(found) = repo.find_category_by_slug(&validated).await? {
                    if found.id != id {
                        return Err(super::slug_conflict("分类", &validated));
                    }
                }
                validated
            }
            None => existing.slug.clone(),
        };

        let update = crate::repositories::sqlx::UpdateCategory {
            name,
            slug: resolved_slug,
            description: params.description.clone(),
            sort_order: params.sort_order,
            cover_node_id: params.cover_node_id,
        };

        repo.update_category(id, &update).await?;

        let category = self.require_category(id).await?;
        let cover = resolve_article_cover(&self.pool, category.cover_node_id, None).await?;

        Ok(AdminCategoryDetail {
            category: CategoryBrief {
                id: category.id,
                name: category.name.clone(),
                slug: category.slug.clone(),
                description: category.description.clone(),
                sort_order: category.sort_order,
                cover_url: cover.cover_url,
                cover_node_id: category.cover_node_id,
                article_count: 0,
                article_count_all: None,
            },
            cover_warning: cover.warning,
        })
    }

    /// 删除分类的影响预检。
    pub async fn preview_category_delete(&self, id: i64) -> AppResult<CategoryDeletePreview> {
        let repo = self.repo();
        let category = self.require_category(id).await?;

        let (public_count, all_count) = repo.count_articles_in_category(id).await?;
        let rows = repo.list_articles_in_category(id, PREVIEW_LIMIT).await?;
        let has_other = repo.has_other_categories(id).await?;
        let targets = repo.list_migrate_targets(id).await?;

        let cover = resolve_article_cover(&self.pool, category.cover_node_id, None).await?;

        // 策略列表。`migrate` 只有存在其它分类时才可用。
        let mut strategies = vec![
            DeleteStrategyOption {
                value: "uncategorize".to_string(),
                label: "置为未分类".to_string(),
            },
            DeleteStrategyOption {
                value: "delete_articles".to_string(),
                label: "连文章一起删".to_string(),
            },
        ];
        if has_other {
            strategies.insert(
                0,
                DeleteStrategyOption {
                    value: "migrate".to_string(),
                    label: "迁移到其他分类".to_string(),
                },
            );
        }

        Ok(CategoryDeletePreview {
            category: CategoryBrief {
                id: category.id,
                name: category.name.clone(),
                slug: category.slug.clone(),
                description: category.description.clone(),
                sort_order: category.sort_order,
                cover_url: cover.cover_url,
                cover_node_id: category.cover_node_id,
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
            strategies,
            has_other_categories: has_other,
            migrate_targets: targets
                .into_iter()
                .map(|t| CategoryBrief {
                    id: t.category.id,
                    name: t.category.name.clone(),
                    slug: t.category.slug.clone(),
                    description: t.category.description.clone(),
                    sort_order: t.category.sort_order,
                    cover_url: None,
                    cover_node_id: t.category.cover_node_id,
                    article_count: t.article_count,
                    article_count_all: Some(t.article_count_all),
                })
                .collect(),
        })
    }

    /// 删除分类。
    ///
    /// ⚠️ **策略必须显式执行** —— 见模块注释。
    pub async fn delete_category(
        &self,
        id: i64,
        strategy: CategoryDeleteStrategy,
        target_category_id: Option<i64>,
    ) -> AppResult<CategoryDeleteResult> {
        let repo = self.repo();
        let category = self.require_category(id).await?;

        // `migrate` 必须给目标分类，且目标不能是自己。
        if strategy == CategoryDeleteStrategy::Migrate {
            let Some(target) = target_category_id else {
                return Err(AppError::business_with(
                    ErrorCode::ValidationFailed,
                    "迁移策略需要指定目标分类",
                ));
            };
            if target == id {
                return Err(AppError::business_with(
                    ErrorCode::ValidationFailed,
                    "目标分类不能是分类自己",
                ));
            }
            if repo.find_category(target).await?.is_none() {
                return Err(AppError::business(ErrorCode::CategoryNotFound));
            }
        }

        // 策略在**事务里**执行 —— 先做显式处理，再删分类。
        // 顺序错了 FK 的 SET NULL 会覆盖"迁移"的结果。
        let mut tx = self.pool.begin().await?;

        let now = crate::db::time::format_timestamp(chrono::Utc::now());

        // 每个分支返回 (处理的文章数, 删除的文章数)。
        let (affected, deleted) = match strategy {
            CategoryDeleteStrategy::Migrate => {
                let target = target_category_id.unwrap_or_default();
                let result = sqlx::query(
                    "UPDATE article SET category_id = ?, updated_at = ?
                     WHERE category_id = ?",
                )
                .bind(target)
                .bind(&now)
                .bind(id)
                .execute(&mut *tx)
                .await?;
                (result.rows_affected() as i64, 0)
            }
            CategoryDeleteStrategy::Uncategorized => {
                let result = sqlx::query(
                    "UPDATE article SET category_id = NULL, updated_at = ?
                     WHERE category_id = ?",
                )
                .bind(&now)
                .bind(id)
                .execute(&mut *tx)
                .await?;
                (result.rows_affected() as i64, 0)
            }
            CategoryDeleteStrategy::DeleteArticles => {
                let result = sqlx::query("DELETE FROM article WHERE category_id = ?")
                    .bind(id)
                    .execute(&mut *tx)
                    .await?;
                let count = result.rows_affected() as i64;
                (count, count)
            }
        };

        // 最后删分类本身。
        let deleted_category = sqlx::query("DELETE FROM category WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;

        tx.commit().await?;

        Ok(CategoryDeleteResult {
            success: deleted_category.rows_affected() > 0,
            category_id: category.id,
            affected_articles: affected,
            deleted_articles: deleted,
            strategy: strategy.as_str().to_string(),
        })
    }

    // ---- 内部辅助 ----

    /// 新建标签时的同名警告。
    pub(super) async fn tag_name_warnings_for_new(&self, name: &str) -> Vec<String> {
        let repo = self.repo();
        match repo.find_tags_by_name(name).await {
            Ok(same) if !same.is_empty() => vec![super::tag_name_warning(name)],
            _ => Vec::new(),
        }
    }
}
