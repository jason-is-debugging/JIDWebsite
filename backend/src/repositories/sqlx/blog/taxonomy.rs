//! 分类与标签的数据访问。
//!
//! ⚠️ **计数口径的两个坑**（数据模型 §4.2）：
//!
//! 1. `COUNT(a.id)` 不用 `COUNT(*)` —— LEFT JOIN 下 `COUNT(*)` 会把
//!    无文章的分类算成 1。
//! 2. 访客侧分类计数的过滤条件写在 `LEFT JOIN ... ON` 里，**不写 WHERE 里** ——
//!    写在 WHERE 里会把无文章的分类整个过滤掉。

use chrono::Utc;
use sqlx::{Row, Sqlite};

use crate::error::AppResult;
use crate::models::blog::{CategoryId, TagColor};

use super::{is_unique_violation, map_category, SqlxBlogRepository};

/// 新建分类的入参。
#[derive(Debug, Clone)]
pub struct NewCategory {
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub sort_order: i32,
    pub cover_node_id: Option<i64>,
}

/// 更新分类的入参。
#[derive(Debug, Clone)]
pub struct UpdateCategory {
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    pub sort_order: i32,
    pub cover_node_id: Option<i64>,
}

/// 新建标签的入参。
#[derive(Debug, Clone)]
pub struct NewTag {
    pub name: String,
    pub slug: String,
    pub color: TagColor,
}

/// 更新标签的入参。
#[derive(Debug, Clone)]
pub struct UpdateTag {
    pub name: String,
    pub slug: String,
    pub color: TagColor,
}

/// 分类与其计数。
#[derive(Debug, Clone)]
pub struct CategoryWithCounts {
    pub category: crate::models::blog::Category,
    /// 公开文章数。访客侧只下发这个。
    pub article_count: i64,
    /// 全部文章数（含 private + draft）。后台专用。
    pub article_count_all: i64,
}

impl SqlxBlogRepository {
    // ---- 分类 ----

    /// 访客侧分类列表（含公开文章数）。
    ///
    /// ⚠️ **过滤条件写在 `ON` 里** —— 0 篇的分类也要返回（分类是导航结构）。
    pub async fn list_categories_with_counts(&self) -> AppResult<Vec<CategoryWithCounts>> {
        let rows = sqlx::query(
            "SELECT c.id, c.name, c.slug, c.description, c.sort_order, c.cover_node_id,
                    c.created_at, c.updated_at,
                    COUNT(a.id) AS article_count
             FROM category c
             LEFT JOIN article a ON a.category_id = c.id AND a.visibility = 'public'
             GROUP BY c.id, c.name, c.slug, c.description, c.sort_order, c.cover_node_id,
                      c.created_at, c.updated_at
             ORDER BY c.sort_order ASC, c.name ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let items = rows
            .iter()
            .filter_map(|r| {
                Some(CategoryWithCounts {
                    category: map_category(r).ok()?,
                    article_count: r.try_get::<i64, _>("article_count").unwrap_or(0),
                    // 访客侧不返回全量计数。
                    article_count_all: 0,
                })
            })
            .collect::<Vec<_>>();
        Ok(items)
    }

    /// 后台侧分类列表（含全部可见性文章数）。
    pub async fn list_admin_categories_with_counts(&self) -> AppResult<Vec<CategoryWithCounts>> {
        let rows = sqlx::query(
            "SELECT c.id, c.name, c.slug, c.description, c.sort_order, c.cover_node_id,
                    c.created_at, c.updated_at,
                    COUNT(CASE WHEN a.visibility = 'public' THEN 1 END) AS article_count,
                    COUNT(a.id) AS article_count_all
             FROM category c
             LEFT JOIN article a ON a.category_id = c.id
             GROUP BY c.id, c.name, c.slug, c.description, c.sort_order, c.cover_node_id,
                      c.created_at, c.updated_at
             ORDER BY c.sort_order ASC, c.name ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let items = rows
            .iter()
            .filter_map(|r| {
                Some(CategoryWithCounts {
                    category: map_category(r).ok()?,
                    article_count: r.try_get::<i64, _>("article_count").unwrap_or(0),
                    article_count_all: r.try_get::<i64, _>("article_count_all").unwrap_or(0),
                })
            })
            .collect::<Vec<_>>();
        Ok(items)
    }

    /// 按 ID 取分类。
    pub async fn find_category(
        &self,
        id: CategoryId,
    ) -> AppResult<Option<crate::models::blog::Category>> {
        let row = sqlx::query(
            "SELECT id, name, slug, description, sort_order, cover_node_id, created_at, updated_at
             FROM category WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(map_category(&r)?)),
            None => Ok(None),
        }
    }

    /// 按 slug 取分类。
    pub async fn find_category_by_slug(
        &self,
        slug: &str,
    ) -> AppResult<Option<crate::models::blog::Category>> {
        let row = sqlx::query(
            "SELECT id, name, slug, description, sort_order, cover_node_id, created_at, updated_at
             FROM category WHERE slug = ?",
        )
        .bind(slug)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(map_category(&r)?)),
            None => Ok(None),
        }
    }

    /// 按名称查分类。用于查重。
    pub async fn find_category_by_name(
        &self,
        name: &str,
    ) -> AppResult<Option<crate::models::blog::Category>> {
        let row = sqlx::query(
            "SELECT id, name, slug, description, sort_order, cover_node_id, created_at, updated_at
             FROM category WHERE name = ?",
        )
        .bind(name)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(map_category(&r)?)),
            None => Ok(None),
        }
    }

    /// 按 slug 查分类。用于查重。
    pub async fn find_category_by_slug_for_conflict(
        &self,
        slug: &str,
    ) -> AppResult<Option<crate::models::blog::Category>> {
        self.find_category_by_slug(slug).await
    }

    /// 新建分类。
    pub async fn insert_category(&self, new: &NewCategory) -> AppResult<CategoryId> {
        let now = crate::db::time::format_timestamp(Utc::now());

        let result = sqlx::query(
            "INSERT INTO category (name, slug, description, sort_order, cover_node_id, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&new.name)
        .bind(&new.slug)
        .bind(&new.description)
        .bind(new.sort_order)
        .bind(new.cover_node_id)
        .bind(&now)
        .bind(&now)
        .execute(&self.pool)
        .await;

        match result {
            Ok(r) => Ok(r.last_insert_rowid()),
            Err(e) if is_unique_violation(&e) => Err(crate::error::AppError::business(
                crate::error::ErrorCode::CategoryNameConflict,
            )),
            Err(e) => Err(e.into()),
        }
    }

    /// 更新分类。
    pub async fn update_category(
        &self,
        id: CategoryId,
        update: &UpdateCategory,
    ) -> AppResult<bool> {
        let now = crate::db::time::format_timestamp(Utc::now());

        let result = sqlx::query(
            "UPDATE category SET name = ?, slug = ?, description = ?, sort_order = ?,
                    cover_node_id = ?, updated_at = ?
             WHERE id = ?",
        )
        .bind(&update.name)
        .bind(&update.slug)
        .bind(&update.description)
        .bind(update.sort_order)
        .bind(update.cover_node_id)
        .bind(&now)
        .bind(id)
        .execute(&self.pool)
        .await;

        match result {
            Ok(r) => Ok(r.rows_affected() > 0),
            Err(e) if is_unique_violation(&e) => Err(crate::error::AppError::business(
                crate::error::ErrorCode::CategoryNameConflict,
            )),
            Err(e) => Err(e.into()),
        }
    }

    /// 删除分类。
    pub async fn delete_category(&self, id: CategoryId) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM category WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// 除自己外还有别的分类吗。决定 `migrate` 选项是否可用。
    pub async fn has_other_categories(&self, id: CategoryId) -> AppResult<bool> {
        let row = sqlx::query("SELECT EXISTS(SELECT 1 FROM category WHERE id <> ?) AS has")
            .bind(id)
            .fetch_one(&self.pool)
            .await?;

        Ok(row.try_get::<i64, _>("has").unwrap_or(0) > 0)
    }

    /// 可迁移的目标分类（不含自己）。
    pub async fn list_migrate_targets(&self, id: CategoryId) -> AppResult<Vec<CategoryWithCounts>> {
        let rows = sqlx::query(
            "SELECT c.id, c.name, c.slug, c.description, c.sort_order, c.cover_node_id,
                    c.created_at, c.updated_at,
                    COUNT(CASE WHEN a.visibility = 'public' THEN 1 END) AS article_count,
                    COUNT(a.id) AS article_count_all
             FROM category c
             LEFT JOIN article a ON a.category_id = c.id
             WHERE c.id <> ?
             GROUP BY c.id, c.name, c.slug, c.description, c.sort_order, c.cover_node_id,
                      c.created_at, c.updated_at
             ORDER BY c.sort_order ASC, c.name ASC",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await?;

        let items = rows
            .iter()
            .filter_map(|r| {
                Some(CategoryWithCounts {
                    category: map_category(r).ok()?,
                    article_count: r.try_get::<i64, _>("article_count").unwrap_or(0),
                    article_count_all: r.try_get::<i64, _>("article_count_all").unwrap_or(0),
                })
            })
            .collect::<Vec<_>>();
        Ok(items)
    }

    /// 查一批分类 ID 里哪些存在。
    pub async fn existing_category_ids(&self, ids: &[CategoryId]) -> AppResult<Vec<CategoryId>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let mut builder =
            sqlx::QueryBuilder::<Sqlite>::new("SELECT id FROM category WHERE id IN (");
        let mut separated = builder.separated(", ");
        for id in ids {
            separated.push_bind(id);
        }
        builder.push(") ORDER BY id");

        let rows = builder.build().fetch_all(&self.pool).await?;
        Ok(rows
            .iter()
            .filter_map(|r| r.try_get::<i64, _>("id").ok())
            .collect())
    }
}
