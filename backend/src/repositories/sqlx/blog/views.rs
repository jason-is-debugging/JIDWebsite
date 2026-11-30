//! 阅读量去重与计数。
//!
//! 契约：数据模型 §2.5.3 的判定逻辑。
//!
//! ```text
//! ① 管理员请求 → 不计数
//! ② cookie 为空 → 生成一个写回 Cookie
//! ③ ip_hash = sha256(salt + ':' + 归一化IP)[:16]
//!    visitor_hash = sha256(cookie + '|' + ip_hash)
//! ④ 时间窗内已有记录 → 不计数
//! ⑤ 插入去重记录（主键冲突 = 并发重复，只计一次）
//! ⑥ 累加 view_count
//! ```
//!
//! ⚠️ **第 ⑥ 步不在事务里** —— 计数失败不该让去重记录回滚。
//! 两种偏差都极小且罕见，选简单的那个。

use chrono::{DateTime, Utc};
use sqlx::Row;

use crate::error::AppResult;
use crate::models::blog::ArticleId;

use super::SqlxBlogRepository;

/// 去重时间窗（小时）。
pub const VIEW_WINDOW_HOURS: i64 = 24;

/// 清理阈值：过期记录超过这个数才清。
///
/// **不实现定时清理任务**（数据模型 B-73）—— 计数时顺手清一点。
/// 清理不影响任何功能正确性，只是表会慢慢变大。
const CLEANUP_THRESHOLD: i64 = 1000;

/// 访客身份的输入。
#[derive(Debug, Clone)]
pub struct VisitorIdentity {
    /// Cookie 里的随机值。空 = 这次没有。
    pub cookie_value: Option<String>,
    /// 归一化后的 IP。`None` = 拿不到。
    pub normalized_ip: Option<String>,
}

/// 计数的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewCountOutcome {
    /// 已计数。
    Counted,
    /// 24 小时内已访问过，未计数。
    AlreadyViewed,
    /// 文章不存在。
    ArticleMissing,
}

impl SqlxBlogRepository {
    /// 记一次阅读。**管理员不计数**由调用方保证（service 层判断）。
    ///
    /// `visitor_hash` 由 service 层算好传进来 —— 盐从哪来、IP 怎么归一化
    /// 是服务层的职责，仓储层不碰。
    pub async fn count_view(
        &self,
        article_id: ArticleId,
        visitor_hash: &str,
    ) -> AppResult<ViewCountOutcome> {
        // 文章不存在 → 不计数。
        let exists = sqlx::query("SELECT EXISTS(SELECT 1 FROM article WHERE id = ?) AS e")
            .bind(article_id)
            .fetch_one(&self.pool)
            .await?;
        if exists.try_get::<i64, _>("e").unwrap_or(0) == 0 {
            return Ok(ViewCountOutcome::ArticleMissing);
        }

        let now = Utc::now();
        let window_start = now - chrono::Duration::hours(VIEW_WINDOW_HOURS);
        let now_str = crate::db::time::format_timestamp(now);
        let window_start_str = crate::db::time::format_timestamp(window_start);

        // ① 时间窗内已有记录 → 不计数。
        let recent = sqlx::query(
            "SELECT EXISTS(
                SELECT 1 FROM post_view
                WHERE post_id = ? AND visitor_hash = ? AND viewed_at >= ?
             ) AS e",
        )
        .bind(article_id)
        .bind(visitor_hash)
        .bind(&window_start_str)
        .fetch_one(&self.pool)
        .await?;
        if recent.try_get::<i64, _>("e").unwrap_or(0) > 0 {
            return Ok(ViewCountOutcome::AlreadyViewed);
        }

        // ② 插入去重记录。主键冲突 = 并发下的重复请求，已被前面的请求计入。
        let insert = sqlx::query(
            "INSERT OR REPLACE INTO post_view (post_id, visitor_hash, viewed_at) VALUES (?, ?, ?)",
        )
        .bind(article_id)
        .bind(visitor_hash)
        .bind(&now_str)
        .execute(&self.pool)
        .await;

        if let Err(e) = insert {
            if super::is_unique_violation(&e) {
                return Ok(ViewCountOutcome::AlreadyViewed);
            }
            return Err(e.into());
        }

        // ③ 累加阅读量。**不动 `updated_at`**（数据模型 B-76）——
        //    否则每读一次文章就在后台列表里跳位。
        sqlx::query("UPDATE article SET view_count = view_count + 1 WHERE id = ?")
            .bind(article_id)
            .execute(&self.pool)
            .await?;

        // ④ 低频顺手清理过期记录。
        self.cleanup_expired_views(&window_start_str).await;

        Ok(ViewCountOutcome::Counted)
    }

    /// 清理过期记录。只在数量超过阈值时才动手。
    async fn cleanup_expired_views(&self, window_start: &str) {
        let count = sqlx::query("SELECT COUNT(*) AS c FROM post_view WHERE viewed_at < ?")
            .bind(window_start)
            .fetch_one(&self.pool)
            .await;

        let Ok(row) = count else {
            return;
        };
        if row.try_get::<i64, _>("c").unwrap_or(0) < CLEANUP_THRESHOLD {
            return;
        }

        if let Err(e) = sqlx::query("DELETE FROM post_view WHERE viewed_at < ?")
            .bind(window_start)
            .execute(&self.pool)
            .await
        {
            tracing::warn!(error = %e, "清理过期阅读记录失败，不影响计数");
        }
    }

    /// 查去重记录是否存在。用于测试与排查。
    pub async fn has_view_record(
        &self,
        article_id: ArticleId,
        visitor_hash: &str,
    ) -> AppResult<bool> {
        let row = sqlx::query(
            "SELECT EXISTS(SELECT 1 FROM post_view WHERE post_id = ? AND visitor_hash = ?) AS e",
        )
        .bind(article_id)
        .bind(visitor_hash)
        .fetch_one(&self.pool)
        .await?;

        Ok(row.try_get::<i64, _>("e").unwrap_or(0) > 0)
    }

    /// 去重记录数。用于测试。
    pub async fn count_view_records(&self) -> AppResult<i64> {
        let row = sqlx::query("SELECT COUNT(*) AS c FROM post_view")
            .fetch_one(&self.pool)
            .await?;

        Ok(row.try_get::<i64, _>("c").unwrap_or(0))
    }

    /// 手动设置某条去重记录的时间。用于测试时间窗边界。
    pub async fn set_view_record_time(
        &self,
        article_id: ArticleId,
        visitor_hash: &str,
        viewed_at: DateTime<Utc>,
    ) -> AppResult<()> {
        sqlx::query("UPDATE post_view SET viewed_at = ? WHERE post_id = ? AND visitor_hash = ?")
            .bind(crate::db::time::format_timestamp(viewed_at))
            .bind(article_id)
            .bind(visitor_hash)
            .execute(&self.pool)
            .await?;

        Ok(())
    }
}
