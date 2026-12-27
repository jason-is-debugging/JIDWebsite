//! 标签的数据访问。
//!
//! 拆出来单独放 —— 分类与标签的字段、约束、索引都不一样，
//! 混在一个文件里改一处容易碰坏另一处。

use chrono::Utc;
use sqlx::{Row, Sqlite};

use crate::error::AppResult;
use crate::models::blog::{Tag, TagId};
use crate::repositories::sqlx::blog::{NewTag, UpdateTag};

use super::{is_unique_violation, map_tag, SqlxBlogRepository};

/// 标签与其计数。
#[derive(Debug, Clone)]
pub struct TagWithCounts {
    pub tag: Tag,
    /// 公开文章数。访客侧只下发这个。
    pub article_count: i64,
    /// 全部文章数（含 private + draft）。后台专用。
    pub article_count_all: i64,
}

impl SqlxBlogRepository {
    // ---- 标签 ----

    /// 访客侧标签云（含公开文章数）。
    ///
    /// ⚠️ **用 `JOIN` 不是 `LEFT JOIN`** —— 空标签（0 篇）不返回。
    /// `HAVING COUNT(a.id) > 0` 是双保险。
    pub async fn list_tags_with_counts(&self) -> AppResult<Vec<TagWithCounts>> {
        let rows = sqlx::query(
            "SELECT t.id, t.name, t.slug, t.color, t.created_at, t.updated_at,
                COUNT(a.id) AS article_count
         FROM tag t
         JOIN article_tag at ON at.tag_id = t.id
         JOIN article a ON a.id = at.post_id AND a.visibility = 'public'
         GROUP BY t.id, t.name, t.slug, t.color, t.created_at, t.updated_at
         HAVING COUNT(a.id) > 0
         ORDER BY COUNT(a.id) DESC, t.name ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let items = rows
            .iter()
            .filter_map(|r| {
                Some(TagWithCounts {
                    tag: map_tag(r).ok()?,
                    article_count: r.try_get::<i64, _>("article_count").unwrap_or(0),
                    article_count_all: 0,
                })
            })
            .collect::<Vec<_>>();
        Ok(items)
    }

    /// 有公开文章的标签总数。与上面的查询同口径。
    pub async fn count_public_tags(&self) -> AppResult<i64> {
        let row = sqlx::query(
            "SELECT COUNT(*) AS c FROM (
            SELECT t.id
            FROM tag t
            JOIN article_tag at ON at.tag_id = t.id
            JOIN article a ON a.id = at.post_id AND a.visibility = 'public'
            GROUP BY t.id
            HAVING COUNT(a.id) > 0
         )",
        )
        .fetch_one(&self.pool)
        .await?;

        Ok(row.try_get::<i64, _>("c").unwrap_or(0))
    }

    /// 后台侧标签列表（含全部可见性文章数，**包含 0 篇的标签**）。
    pub async fn list_admin_tags_with_counts(&self) -> AppResult<Vec<TagWithCounts>> {
        let rows = sqlx::query(
            "SELECT t.id, t.name, t.slug, t.color, t.created_at, t.updated_at,
                COUNT(CASE WHEN a.visibility = 'public' THEN 1 END) AS article_count,
                COUNT(a.id) AS article_count_all
         FROM tag t
         LEFT JOIN article_tag at ON at.tag_id = t.id
         LEFT JOIN article a ON a.id = at.post_id
         GROUP BY t.id, t.name, t.slug, t.color, t.created_at, t.updated_at
         ORDER BY COUNT(a.id) DESC, t.name ASC, t.id ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        let items = rows
            .iter()
            .filter_map(|r| {
                Some(TagWithCounts {
                    tag: map_tag(r).ok()?,
                    article_count: r.try_get::<i64, _>("article_count").unwrap_or(0),
                    article_count_all: r.try_get::<i64, _>("article_count_all").unwrap_or(0),
                })
            })
            .collect::<Vec<_>>();
        Ok(items)
    }

    /// 按 ID 取标签。
    pub async fn find_tag(&self, id: TagId) -> AppResult<Option<crate::models::blog::Tag>> {
        let row = sqlx::query(
            "SELECT id, name, slug, color, created_at, updated_at FROM tag WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(map_tag(&r)?)),
            None => Ok(None),
        }
    }

    /// 按 slug 取标签。
    pub async fn find_tag_by_slug(
        &self,
        slug: &str,
    ) -> AppResult<Option<crate::models::blog::Tag>> {
        let row = sqlx::query(
            "SELECT id, name, slug, color, created_at, updated_at FROM tag WHERE slug = ?",
        )
        .bind(slug)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(map_tag(&r)?)),
            None => Ok(None),
        }
    }

    /// 按名称查标签（查重用）。
    pub async fn find_tags_by_name(&self, name: &str) -> AppResult<Vec<crate::models::blog::Tag>> {
        let rows = sqlx::query(
        "SELECT id, name, slug, color, created_at, updated_at FROM tag WHERE name = ? ORDER BY id",
    )
    .bind(name)
    .fetch_all(&self.pool)
    .await?;

        let items = rows
            .iter()
            .filter_map(|r| map_tag(r).ok())
            .collect::<Vec<_>>();
        Ok(items)
    }

    /// 新建标签。
    pub async fn insert_tag(&self, new: &NewTag) -> AppResult<TagId> {
        let now = crate::db::time::format_timestamp(Utc::now());

        let result = sqlx::query(
            "INSERT INTO tag (name, slug, color, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&new.name)
        .bind(&new.slug)
        .bind(new.color.as_str())
        .bind(&now)
        .bind(&now)
        .execute(&self.pool)
        .await;

        match result {
            Ok(r) => Ok(r.last_insert_rowid()),
            Err(e) if is_unique_violation(&e) => Err(crate::error::AppError::business(
                crate::error::ErrorCode::SlugConflict,
            )),
            Err(e) => Err(e.into()),
        }
    }

    /// 更新标签。
    pub async fn update_tag(&self, id: TagId, update: &UpdateTag) -> AppResult<bool> {
        let now = crate::db::time::format_timestamp(Utc::now());

        let result = sqlx::query(
            "UPDATE tag SET name = ?, slug = ?, color = ?, updated_at = ? WHERE id = ?",
        )
        .bind(&update.name)
        .bind(&update.slug)
        .bind(update.color.as_str())
        .bind(&now)
        .bind(id)
        .execute(&self.pool)
        .await;

        match result {
            Ok(r) => Ok(r.rows_affected() > 0),
            Err(e) if is_unique_violation(&e) => Err(crate::error::AppError::business(
                crate::error::ErrorCode::SlugConflict,
            )),
            Err(e) => Err(e.into()),
        }
    }

    /// 删除标签。
    ///
    /// `article_tag` 的 FK 是 `ON DELETE CASCADE` —— 关联行随标签行一起消失，
    /// 这就是"删标签默认只解绑"的物理实现。
    pub async fn delete_tag(&self, id: TagId) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM tag WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// 显式解绑一篇文章的某个标签。
    ///
    /// `unbind` 策略下**文章本身不受影响** —— 只删关联行。
    /// ⚠️ 不改文章的 `updated_at` 与 `revision` —— 标签关联是附属关系不是内容。
    pub async fn unbind_tag(&self, tag_id: TagId) -> AppResult<i64> {
        let result = sqlx::query("DELETE FROM article_tag WHERE tag_id = ?")
            .bind(tag_id)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() as i64)
    }

    /// 标签下的文章 ID 列表。
    pub async fn article_ids_in_tag(&self, tag_id: TagId) -> AppResult<Vec<i64>> {
        let rows = sqlx::query("SELECT post_id FROM article_tag WHERE tag_id = ? ORDER BY post_id")
            .bind(tag_id)
            .fetch_all(&self.pool)
            .await?;

        Ok(rows
            .iter()
            .filter_map(|r| r.try_get::<i64, _>("post_id").ok())
            .collect())
    }

    /// 查一批标签 ID 里哪些存在。
    pub async fn existing_tag_ids(&self, ids: &[TagId]) -> AppResult<Vec<TagId>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let mut builder = sqlx::QueryBuilder::<Sqlite>::new("SELECT id FROM tag WHERE id IN (");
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
