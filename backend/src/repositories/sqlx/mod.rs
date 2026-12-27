//! SQLx 数据访问实现。
//!
//! **只用 SQLite**（契约 §六 B-01）。SQLite 有两处与通用 SQL 不同，
//! 这里统一收口：
//!
//! - **时间**：没有原生时间类型，用 TEXT 存 ISO 8601 UTC 字符串
//!   （`db::time`），字典序即时间序。
//! - **布尔**：没有原生布尔类型，用 INTEGER 0/1 存。
//!   读出来**必须转成 `bool`**，不能让 `1`/`0` 漏到 JSON 响应里。
//!
//! 查询全部参数化，不拼接 SQL 字符串。

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::sqlite::SqliteRow;
use sqlx::Row;

use crate::error::{AppError, AppResult};
use crate::models::{AdminId, AdminUser, Session, SessionId};
use crate::repositories::{AdminRepository, SessionRepository};

mod site_config;

pub use site_config::SqlxSiteConfigRepository;

pub mod drive;

pub use drive::{
    DriveNodeWithPermission, HomeFile, NewDriveNode, PermissionResolution, SearchHit, SearchRole,
    SqlxDriveRepository, SubtreeStats,
};

pub mod blog;

pub use blog::{
    AdminArticleListQuery, ArticleListQuery, NewArticle, NewCategory, NewTag, SearchQuery,
    SqlxBlogRepository, UpdateArticle, UpdateCategory, UpdateTag, VisibilityCounts,
};

mod media_ref;

pub use media_ref::{MediaRefWithTitle, SqlxMediaRefRepository};

/// 从任意一行取字符串字段。
pub(super) fn row_string(row: &SqliteRow, col: &str) -> AppResult<String> {
    row.try_get::<String, _>(col)
        .map_err(|e| AppError::Internal(format!("读取列 {col} 失败：{e}")))
}

/// 从任意一行取可选字符串字段。
pub(super) fn row_opt_string(row: &SqliteRow, col: &str) -> AppResult<Option<String>> {
    row.try_get::<Option<String>, _>(col)
        .map_err(|e| AppError::Internal(format!("读取列 {col} 失败：{e}")))
}

/// 从任意一行取整数字段。
pub(super) fn row_i64(row: &SqliteRow, col: &str) -> AppResult<i64> {
    row.try_get::<i64, _>(col)
        .map_err(|e| AppError::Internal(format!("读取列 {col} 失败：{e}")))
}

/// 从任意一行取可选整数字段。
pub(super) fn row_opt_i64(row: &SqliteRow, col: &str) -> AppResult<Option<i64>> {
    row.try_get::<Option<i64>, _>(col)
        .map_err(|e| AppError::Internal(format!("读取列 {col} 失败：{e}")))
}

/// 从任意一行取布尔字段。
///
/// SQLite 没有原生布尔类型，列里存的是 INTEGER 0/1。
/// 驱动支持直接解出 `bool`，但为了兼容"列被手工写成了别的整数值"的情况，
/// 这里按整数读、再自己转 —— 读出来的永远是 `true`/`false`，不会是 `1`/`0`。
pub(super) fn row_opt_bool(row: &SqliteRow, col: &str) -> AppResult<Option<bool>> {
    if let Some(v) = row_opt_i64(row, col)? {
        return Ok(Some(v != 0));
    }

    // 兜底：某些驱动能直接解出 bool。
    row.try_get::<Option<bool>, _>(col)
        .map_err(|e| AppError::Internal(format!("读取列 {col} 失败：{e}")))
}

/// 从任意一行取时间字段。
///
/// 时间列以 RFC 3339 字符串存储（见 `db::time`），这里解析回强类型。
pub(super) fn row_timestamp(row: &SqliteRow, col: &str) -> AppResult<DateTime<Utc>> {
    let raw = row_string(row, col)?;
    crate::db::time::parse_timestamp(&raw)
}

/// 从任意一行取可选时间字段。
pub(super) fn row_opt_timestamp(row: &SqliteRow, col: &str) -> AppResult<Option<DateTime<Utc>>> {
    match row_opt_string(row, col)? {
        Some(raw) => Ok(Some(crate::db::time::parse_timestamp(&raw)?)),
        None => Ok(None),
    }
}

/// 把一行会话记录映射成 `Session`。
///
/// 两个会话查询（过滤过期 / 不过滤过期）列完全一样，映射逻辑抽一份 ——
/// 复制粘贴的版本迟早会漏改一列。
fn map_session_row(row: &SqliteRow) -> AppResult<Session> {
    Ok(Session {
        id: row_i64(row, "id")?,
        admin_id: row_i64(row, "admin_id")?,
        token_hash: row_string(row, "token_hash")?,
        user_agent: row_opt_string(row, "user_agent")?,
        ip_address: row_opt_string(row, "ip_address")?,
        expires_at: row_timestamp(row, "expires_at")?,
        created_at: row_timestamp(row, "created_at")?,
        last_used_at: row_timestamp(row, "last_used_at")?,
    })
}

/// 判断 SQL 错误是否是唯一约束冲突。
///
/// SQLite 的唯一约束冲突错误码是 `SQLITE_CONSTRAINT_UNIQUE`（2067），
/// 错误信息里含 "UNIQUE constraint failed"。
/// 唯一约束是并发初始化唯一可靠的防线，所以这个判断必须准。
fn is_unique_violation(err: &sqlx::Error) -> bool {
    match err {
        sqlx::Error::Database(db_err) => {
            let msg = db_err.message().to_lowercase();
            msg.contains("unique") || msg.contains("duplicate")
        }
        _ => false,
    }
}

/// 判断 SQL 错误是不是撞了"最多一行草稿"的部分唯一索引。
///
/// 索引 `uq_site_config_single_draft` 作用在 `site_config.status` 上，
/// 冲突时报 "UNIQUE constraint failed: site_config.status"。
///
/// 要和 `uq_site_config_status_version`（版本号唯一）区分开：
/// 前者是"草稿已经有了一行"，改成更新即可；
/// 后者是"版本号撞了"，说明版本分配还有竞态。
pub(super) fn is_single_draft_violation(err: &sqlx::Error) -> bool {
    match err {
        sqlx::Error::Database(db_err) => {
            let msg = db_err.message().to_lowercase();
            msg.contains("unique constraint failed")
                && msg.contains("site_config.status")
                && !msg.contains("site_config.status, site_config.version")
        }
        _ => false,
    }
}

/// SQLx 版管理员仓储。
pub struct SqlxAdminRepository {
    pool: sqlx::SqlitePool,
}

impl SqlxAdminRepository {
    pub fn new(pool: sqlx::SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AdminRepository for SqlxAdminRepository {
    async fn find_by_username(&self, username: &str) -> AppResult<Option<AdminUser>> {
        let row = sqlx::query(
            "SELECT id, username, password_hash, created_at FROM admin_account WHERE username = ?",
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(AdminUser {
                id: row_i64(&r, "id")?,
                username: row_string(&r, "username")?,
                password_hash: row_string(&r, "password_hash")?,
                created_at: row_timestamp(&r, "created_at")?,
            })),
            None => Ok(None),
        }
    }

    async fn find_by_id(&self, id: AdminId) -> AppResult<Option<AdminUser>> {
        let row = sqlx::query(
            "SELECT id, username, password_hash, created_at FROM admin_account WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(AdminUser {
                id: row_i64(&r, "id")?,
                username: row_string(&r, "username")?,
                password_hash: row_string(&r, "password_hash")?,
                created_at: row_timestamp(&r, "created_at")?,
            })),
            None => Ok(None),
        }
    }

    async fn exists_any_admin(&self) -> AppResult<bool> {
        // 初始化状态的唯一判据：表里有没有行。
        let row = sqlx::query("SELECT COUNT(*) AS cnt FROM admin_account")
            .fetch_one(&self.pool)
            .await?;
        Ok(row_i64(&row, "cnt")? > 0)
    }

    async fn create_admin(
        &self,
        username: &str,
        password_hash: &str,
    ) -> AppResult<Option<AdminUser>> {
        let now = crate::db::time::format_timestamp(Utc::now());

        // 用 RETURNING 拿自增 ID：SQLite 3.35+ 支持 RETURNING。
        // 各产品对 `last_insert_id()` 的返回行为不一致，
        // RETURNING 是更稳的写法。
        let result = sqlx::query(
            "INSERT INTO admin_account (username, password_hash, created_at, updated_at) \
             VALUES (?, ?, ?, ?) RETURNING id",
        )
        .bind(username)
        .bind(password_hash)
        .bind(&now)
        .bind(&now)
        .fetch_optional(&self.pool)
        .await;

        let row = match result {
            Ok(Some(r)) => r,
            Ok(None) => return Ok(None),
            // 用户名冲突：唯一约束拦下了，语义上等价于"已存在"。
            Err(e) if is_unique_violation(&e) => return Ok(None),
            Err(e) => return Err(e.into()),
        };

        let id = row_i64(&row, "id")?;

        Ok(Some(AdminUser {
            id,
            username: username.to_string(),
            password_hash: password_hash.to_string(),
            created_at: Utc::now(),
        }))
    }

    async fn count_failed_attempts(&self, username: &str, since: DateTime<Utc>) -> AppResult<i64> {
        let row = sqlx::query(
            "SELECT COUNT(*) AS cnt FROM login_attempt \
             WHERE username = ? AND succeeded = FALSE AND created_at >= ?",
        )
        .bind(username)
        .bind(crate::db::time::format_timestamp(since))
        .fetch_one(&self.pool)
        .await?;
        Ok(row_i64(&row, "cnt")?)
    }

    async fn count_failed_attempts_by_ip(&self, ip: &str, since: DateTime<Utc>) -> AppResult<i64> {
        let row = sqlx::query(
            "SELECT COUNT(*) AS cnt FROM login_attempt \
             WHERE ip_address = ? AND succeeded = FALSE AND created_at >= ?",
        )
        .bind(ip)
        .bind(crate::db::time::format_timestamp(since))
        .fetch_one(&self.pool)
        .await?;
        Ok(row_i64(&row, "cnt")?)
    }

    async fn record_login_failure(
        &self,
        username: &str,
        ip: &str,
        succeeded: bool,
    ) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO login_attempt (username, ip_address, succeeded, created_at) \
             VALUES (?, ?, ?, ?)",
        )
        .bind(username)
        .bind(ip)
        .bind(succeeded)
        .bind(crate::db::time::format_timestamp(Utc::now()))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn clear_login_attempts(&self, username: &str) -> AppResult<()> {
        sqlx::query("DELETE FROM login_attempt WHERE username = ?")
            .bind(username)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

/// SQLx 版会话仓储。
pub struct SqlxSessionRepository {
    pool: sqlx::SqlitePool,
}

impl SqlxSessionRepository {
    pub fn new(pool: sqlx::SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl SessionRepository for SqlxSessionRepository {
    async fn create_session(
        &self,
        admin_id: AdminId,
        token_hash: &str,
        user_agent: Option<&str>,
        ip_address: Option<&str>,
        expires_at: DateTime<Utc>,
    ) -> AppResult<Session> {
        let now = Utc::now();
        sqlx::query(
            "INSERT INTO admin_session \
             (admin_id, token_hash, user_agent, ip_address, expires_at, created_at, last_used_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(admin_id)
        .bind(token_hash)
        .bind(user_agent)
        .bind(ip_address)
        .bind(crate::db::time::format_timestamp(expires_at))
        .bind(crate::db::time::format_timestamp(now))
        .bind(crate::db::time::format_timestamp(now))
        .execute(&self.pool)
        .await?;

        Ok(Session {
            id: 0,
            admin_id,
            token_hash: token_hash.to_string(),
            user_agent: user_agent.map(str::to_string),
            ip_address: ip_address.map(str::to_string),
            expires_at,
            created_at: now,
            last_used_at: now,
        })
    }

    async fn find_valid_session(&self, token_hash: &str) -> AppResult<Option<Session>> {
        let row = sqlx::query(
            "SELECT id, admin_id, token_hash, user_agent, ip_address, expires_at, created_at, last_used_at \
             FROM admin_session WHERE token_hash = ? AND expires_at > ?",
        )
        .bind(token_hash)
        .bind(crate::db::time::format_timestamp(Utc::now()))
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(map_session_row(&r)?)),
            None => Ok(None),
        }
    }

    /// 按摘要查会话，不过滤过期。
    ///
    /// `token_hash` 上有 UNIQUE 约束（自带索引），所以这条查询走索引 ——
    /// 比 `find_valid_session` 多一次索引查找，换来"过期"与"无效"可区分。
    async fn find_session_by_hash(&self, token_hash: &str) -> AppResult<Option<Session>> {
        let row = sqlx::query(
            "SELECT id, admin_id, token_hash, user_agent, ip_address, expires_at, created_at, last_used_at \
             FROM admin_session WHERE token_hash = ?",
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await?;

        match row {
            Some(r) => Ok(Some(map_session_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn delete_session(&self, token_hash: &str) -> AppResult<()> {
        sqlx::query("DELETE FROM admin_session WHERE token_hash = ?")
            .bind(token_hash)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn purge_expired_sessions(&self) -> AppResult<u64> {
        let result = sqlx::query("DELETE FROM admin_session WHERE expires_at <= ?")
            .bind(crate::db::time::format_timestamp(Utc::now()))
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected())
    }

    async fn touch_session(&self, id: SessionId) -> AppResult<()> {
        sqlx::query("UPDATE admin_session SET last_used_at = ? WHERE id = ?")
            .bind(crate::db::time::format_timestamp(Utc::now()))
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
