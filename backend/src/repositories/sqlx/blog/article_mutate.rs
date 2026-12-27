//! 文章的流转操作：可见性、置顶、阅读量、批量。
//!
//! 拆出来单独放 —— 这些操作共享一条硬规则：
//! **所有写路径 `revision` +1**，只有阅读量相关操作不动版本号。

use chrono::Utc;
use sqlx::{Row, Sqlite};

use crate::error::AppResult;
use crate::models::blog::{ArticleId, Visibility};

use super::SqlxBlogRepository;

impl SqlxBlogRepository {
    /// 流转可见性（单篇）。
    ///
    /// ⚠️ **一条 UPDATE 完成全部逻辑**。`CASE` 里读的是 `visibility` 的旧值 ——
    /// SQLite 的 `UPDATE` 里，同一行的其它列引用的是更新前的值，
    /// 这正好实现"流转前不是 public 才写时间"。
    pub async fn update_visibility(
        &self,
        id: ArticleId,
        new_visibility: Visibility,
        expected_revision: Option<i64>,
    ) -> AppResult<Option<(Visibility, Option<String>, i64)>> {
        let now = crate::db::time::format_timestamp(Utc::now());

        let mut builder = sqlx::QueryBuilder::<Sqlite>::new(
            "UPDATE article SET
            visibility = ",
        );
        builder.push_bind(new_visibility.as_str());
        builder.push(
            ", published_at = CASE
            WHEN ",
        );
        builder.push_bind(new_visibility.as_str());
        builder.push(" = 'public' AND visibility <> 'public' THEN ");
        builder.push_bind(now.clone());
        builder.push(" ELSE published_at END, updated_at = ");
        builder.push_bind(now.clone());
        builder.push(", revision = revision + 1 WHERE id = ");
        builder.push_bind(id);

        if let Some(rev) = expected_revision {
            builder.push(" AND revision = ");
            builder.push_bind(rev);
        }

        let result = builder.build().execute(&self.pool).await?;

        if result.rows_affected() == 0 {
            return Ok(None);
        }

        let row =
            sqlx::query("SELECT visibility, published_at, revision FROM article WHERE id = ?")
                .bind(id)
                .fetch_one(&self.pool)
                .await?;

        Ok(Some((
            Visibility::from_str_lossy(&row.try_get::<String, _>("visibility")?),
            row.try_get::<Option<String>, _>("published_at")?,
            row.try_get::<i64, _>("revision")?,
        )))
    }

    /// 切换置顶。
    pub async fn set_top(&self, id: ArticleId, is_top: bool) -> AppResult<Option<i64>> {
        let now = crate::db::time::format_timestamp(Utc::now());

        let result = sqlx::query(
            "UPDATE article SET is_top = ?, updated_at = ?, revision = revision + 1 WHERE id = ?",
        )
        .bind(if is_top { 1i64 } else { 0i64 })
        .bind(&now)
        .bind(id)
        .execute(&self.pool)
        .await?;

        if result.rows_affected() == 0 {
            return Ok(None);
        }

        self.current_revision(id).await
    }

    /// 单篇阅读量清零。
    ///
    /// ⚠️ **不改 `revision`，不改 `updated_at`** —— 阅读量是计数器不是内容。
    /// 清零不是内容修改，不该打断正在编辑的自动保存。
    pub async fn reset_view_count(&self, id: ArticleId) -> AppResult<Option<i64>> {
        let row =
            sqlx::query("UPDATE article SET view_count = 0 WHERE id = ? RETURNING view_count")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;

        match row {
            Some(r) => Ok(Some(r.try_get::<i64, _>("view_count").unwrap_or(0))),
            None => Ok(None),
        }
    }

    /// 取清零前的阅读量。
    pub async fn view_count_of(&self, id: ArticleId) -> AppResult<Option<i64>> {
        let row = sqlx::query("SELECT view_count FROM article WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        match row {
            Some(r) => Ok(Some(r.try_get::<i64, _>("view_count").unwrap_or(0))),
            None => Ok(None),
        }
    }

    /// 全部文章阅读量清零。
    ///
    /// `affected` 只算**原来 `view_count > 0`** 的文章 —— 已为 0 的不算"被修改"。
    pub async fn reset_all_view_counts(&self) -> AppResult<(i64, i64)> {
        let total_row = sqlx::query("SELECT COALESCE(SUM(view_count), 0) AS total FROM article")
            .fetch_one(&self.pool)
            .await?;
        let total_previous = total_row.try_get::<i64, _>("total").unwrap_or(0);

        let result = sqlx::query("UPDATE article SET view_count = 0 WHERE view_count > 0")
            .execute(&self.pool)
            .await?;

        Ok((result.rows_affected() as i64, total_previous))
    }

    /// 删除文章。
    pub async fn delete_article(&self, id: ArticleId) -> AppResult<bool> {
        let result = sqlx::query("DELETE FROM article WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;

        Ok(result.rows_affected() > 0)
    }

    /// 批量删除。
    pub async fn delete_articles(&self, ids: &[ArticleId]) -> AppResult<i64> {
        if ids.is_empty() {
            return Ok(0);
        }

        let mut builder = sqlx::QueryBuilder::<Sqlite>::new("DELETE FROM article WHERE id IN (");
        let mut separated = builder.separated(", ");
        for id in ids {
            separated.push_bind(id);
        }
        builder.push(")");

        let result = builder.build().execute(&self.pool).await?;
        Ok(result.rows_affected() as i64)
    }

    /// 批量改可见性。
    ///
    /// ⚠️ **所有文章写同一个时间戳** —— 由应用层算一次传进去。
    /// 逐篇各自的当前时间会让它们在列表里的排序变成"保存瞬间的顺序"。
    ///
    /// 时间为 `None`（非公开）时**保留原 `published_at`**。
    pub async fn batch_set_visibility(
        &self,
        ids: &[ArticleId],
        new_visibility: Visibility,
    ) -> AppResult<Vec<(ArticleId, Option<String>, i64)>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let now = crate::db::time::format_timestamp(Utc::now());
        let now_param = now.clone();

        let mut builder = sqlx::QueryBuilder::<Sqlite>::new(
            "UPDATE article SET
            visibility = ",
        );
        builder.push_bind(new_visibility.as_str());
        builder.push(
            ", published_at = CASE
            WHEN ",
        );
        builder.push_bind(new_visibility.as_str());
        builder.push(" = 'public' AND visibility <> 'public' THEN ");
        builder.push_bind(now_param);
        builder.push(" ELSE published_at END, updated_at = ");
        builder.push_bind(now);
        builder.push(", revision = revision + 1 WHERE id IN (");
        let mut separated = builder.separated(", ");
        for id in ids {
            separated.push_bind(id);
        }
        builder.push(") RETURNING id, published_at, revision");

        let rows = builder.build().fetch_all(&self.pool).await?;

        Ok(rows
            .iter()
            .filter_map(|r| {
                Some((
                    r.try_get("id").ok()?,
                    r.try_get::<Option<String>, _>("published_at")
                        .ok()
                        .flatten(),
                    r.try_get::<i64, _>("revision").unwrap_or(1),
                ))
            })
            .collect())
    }

    /// 批量改分类。
    pub async fn batch_set_category(
        &self,
        ids: &[ArticleId],
        category_id: Option<i64>,
    ) -> AppResult<i64> {
        if ids.is_empty() {
            return Ok(0);
        }

        let now = crate::db::time::format_timestamp(Utc::now());

        let mut builder = sqlx::QueryBuilder::<Sqlite>::new("UPDATE article SET category_id = ");
        builder.push_bind(category_id);
        builder.push(", updated_at = ");
        builder.push_bind(now);
        builder.push(" WHERE id IN (");
        let mut separated = builder.separated(", ");
        for id in ids {
            separated.push_bind(id);
        }
        builder.push(")");

        let result = builder.build().execute(&self.pool).await?;
        Ok(result.rows_affected() as i64)
    }
}
