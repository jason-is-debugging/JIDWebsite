//! 阶段四扩展：首页聚合所需的公开文章查询。
//!
//! 只查 `visibility = 'public'`，置顶优先、发布时间倒序。
//! 可见性条件写在 SQL 的 WHERE 里，不在内存里过滤。

use crate::error::AppResult;
use crate::models::blog::Article;
use sqlx::Row;

use crate::repositories::sqlx::{blog::map_article, SqlxBlogRepository};

impl SqlxBlogRepository {
    /// 首页「最新博客」：只取公开文章，置顶优先，发布时间倒序。
    pub async fn list_home_articles(&self, limit: i64) -> AppResult<Vec<Article>> {
        let rows = sqlx::query(
            "SELECT * FROM article WHERE visibility = 'public' \
             ORDER BY is_top DESC, COALESCE(published_at, '') DESC, id DESC LIMIT ?",
        )
        .bind(limit.max(0))
        .fetch_all(&self.pool)
        .await?;

        rows.iter().map(map_article).collect()
    }

    /// 取所有公开文章的 slug 与更新时间（sitemap 用）。
    pub async fn list_public_slugs(&self) -> AppResult<Vec<(i64, String, Option<String>)>> {
        let rows = sqlx::query(
            "SELECT id, slug, updated_at FROM article WHERE visibility = 'public' \
             ORDER BY COALESCE(published_at, '') DESC, id DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            out.push((
                r.try_get::<i64, _>("id")?,
                r.try_get::<String, _>("slug")?,
                r.try_get::<Option<String>, _>("updated_at")?,
            ));
        }
        Ok(out)
    }
}
