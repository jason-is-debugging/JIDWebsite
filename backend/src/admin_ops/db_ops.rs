//! 管理员账号的运维写操作。
//!
//! 全部操作都在事务里完成，保证「要么全改，要么全不改」。
//!
//! **关于 `--clear` 与站点配置的关系**（已查证 `backend/migrations/sqlite/`）：
//!
//! - `site_config` 表**没有** `admin_id` 列，也**没有**指向 `admin_account`
//!   的外键 —— 它与管理��账号完全解耦。
//! - `admin_session.admin_id` 有 `ON DELETE CASCADE`，删账号时会连带删会话。
//! - `login_attempt` 与 `admin_account` **没有**外键，靠 `username` 字段松散关联，
//!   所以删账号时必须**显式**按用户名清理。
//!
//! 结论：清除管理员账号**不会**丢失站点配置草稿与已发布版本。

use chrono::Utc;
use sqlx::{Row, SqlitePool};

use crate::admin_ops::args::Failure;
use crate::db::time::format_timestamp;

/// 数据库错误统一映射成 `Failure::Internal`。
///
/// 放在 db_ops 而不是 args —— 数据库错误只可能从这一层冒出来，
/// 放在 args 里会让「纯逻辑模块」名不副实。
impl From<sqlx::Error> for Failure {
    fn from(e: sqlx::Error) -> Self {
        Failure::Internal(format!("数据库错误：{e}"))
    }
}

impl From<crate::error::AppError> for Failure {
    fn from(e: crate::error::AppError) -> Self {
        Failure::Internal(e.to_string())
    }
}

/// 账号行。
#[derive(Debug, Clone)]
pub struct AccountRow {
    pub id: i64,
    pub username: String,
}

/// 列出全部管理员账号。
pub async fn list_accounts(pool: &SqlitePool) -> Result<Vec<AccountRow>, Failure> {
    let rows = sqlx::query("SELECT id, username FROM admin_account ORDER BY id")
        .fetch_all(pool)
        .await?;

    Ok(rows
        .into_iter()
        .map(|r| AccountRow {
            id: r.get::<i64, _>("id"),
            username: r.get::<String, _>("username"),
        })
        .collect())
}

/// 数一下该账号有多少个会话。
pub async fn count_sessions(pool: &SqlitePool, admin_id: i64) -> Result<u64, Failure> {
    let row = sqlx::query("SELECT COUNT(*) AS cnt FROM admin_session WHERE admin_id = ?")
        .bind(admin_id)
        .fetch_one(pool)
        .await?;

    Ok(row.get::<i64, _>("cnt") as u64)
}

/// 数一下该用户名有多少条登录失败记录。
pub async fn count_login_attempts(pool: &SqlitePool, username: &str) -> Result<u64, Failure> {
    let row = sqlx::query("SELECT COUNT(*) AS cnt FROM login_attempt WHERE username = ?")
        .bind(username)
        .fetch_one(pool)
        .await?;

    Ok(row.get::<i64, _>("cnt") as u64)
}

/// 改密码（可选改名）。
///
/// - `new_username` 为 `None` → 只改密码，用户名保持不变。
/// - `new_username` 为 `Some` → 同时改用户名。
///
/// 连带效果：删会话 + 清失败记录 —— 密码变了，旧会话不该继续有效。
/// 改名时失败记录按**新旧两个用户名**都清：新用户名下可能已有历史失败计数。
///
/// `created_at` 保持不变：改名不等于重建账号。
pub async fn update_account(
    pool: &SqlitePool,
    account: &AccountRow,
    hash: &str,
    new_username: Option<&str>,
) -> Result<(), Failure> {
    let mut tx = pool.begin().await?;

    // 一条 UPDATE 处理两种情况：改名时同时更新用户名与密码哈希。
    // 拆成两条虽然也在事务里，但读代码时容易以为「改名不换密码」。
    match new_username {
        Some(name) => {
            sqlx::query(
                "UPDATE admin_account SET username = ?, password_hash = ?, updated_at = ? WHERE id = ?",
            )
            .bind(name)
            .bind(hash)
            .bind(format_timestamp(Utc::now()))
            .bind(account.id)
            .execute(&mut *tx)
            .await?;
        }
        None => {
            sqlx::query("UPDATE admin_account SET password_hash = ?, updated_at = ? WHERE id = ?")
                .bind(hash)
                .bind(format_timestamp(Utc::now()))
                .bind(account.id)
                .execute(&mut *tx)
                .await?;
        }
    }

    sqlx::query("DELETE FROM admin_session WHERE admin_id = ?")
        .bind(account.id)
        .execute(&mut *tx)
        .await?;

    sqlx::query("DELETE FROM login_attempt WHERE username = ?")
        .bind(&account.username)
        .execute(&mut *tx)
        .await?;

    if let Some(name) = new_username {
        sqlx::query("DELETE FROM login_attempt WHERE username = ?")
            .bind(name)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;

    // 审计日志：不记密码，只记账号名。
    match new_username {
        Some(name) => tracing::info!(
            old_username = %account.username,
            username = %name,
            "已重置管理员密码并修改用户名"
        ),
        None => tracing::info!(username = %account.username, "已重置管理员密码"),
    }

    Ok(())
}

/// 清除管理员账号，让站点回到未初始化状态。
///
/// 连带清理：
/// - `admin_session`（外键 `ON DELETE CASCADE` 会连带删，这里显式删一遍
///   是为了在 SQLite 未开 `PRAGMA foreign_keys` 时也保证清干净）
/// - `login_attempt`（**没有**外键，必须显式按用户名删）
///
/// **不影响 `site_config`** —— 那张表与管理账号之间没有任何关联。
///
/// 返回值：被删除的会话数与失败记录数，供 CLI 汇报。
pub async fn clear_account(
    pool: &SqlitePool,
    account: &AccountRow,
) -> Result<ClearOutcome, Failure> {
    let mut tx = pool.begin().await?;

    let sessions = sqlx::query("DELETE FROM admin_session WHERE admin_id = ?")
        .bind(account.id)
        .execute(&mut *tx)
        .await?
        .rows_affected();

    let attempts = sqlx::query("DELETE FROM login_attempt WHERE username = ?")
        .bind(&account.username)
        .execute(&mut *tx)
        .await?
        .rows_affected();

    sqlx::query("DELETE FROM admin_account WHERE id = ?")
        .bind(account.id)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;

    tracing::info!(
        username = %account.username,
        sessions = sessions,
        login_attempts = attempts,
        "已清除管理员账号，站点回到未初始化状态"
    );

    Ok(ClearOutcome {
        sessions: sessions as u64,
        login_attempts: attempts as u64,
    })
}

/// 清除操作的产出。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClearOutcome {
    /// 被删除的会话数。
    pub sessions: u64,
    /// 被删除的登录失败记录数。
    pub login_attempts: u64,
}
