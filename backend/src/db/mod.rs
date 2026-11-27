//! 数据库接入。
//!
//! **只用 SQLite**（契约 §六 B-01）。SQLite 是进程内库，没有独立进程、
//! 没有常驻连接池 —— 这是能部署在 0.5G 内存小机器上的前提。
//!
//! 连接串只认 `sqlite://` 形式，别的 scheme 一律启动失败并说清原因。
//!
//! 连不上时启动直接失败，不带着坏状态往下跑。

use std::time::Duration;

use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use sqlx::Row;

use crate::config::DatabaseConfig;
use crate::error::{AppError, AppResult, ErrorCode};

pub mod migrate;
pub mod time;

/// 校验 `DATABASE_URL` 是不是 SQLite 连接串。
///
/// 只接受 `sqlite://` 与 `sqlite:` 两种前缀。前者是文档里的标准写法，
/// 后者是 SQLite 自身的惯用简写，一并接受。
///
/// 不接受别的 scheme 是有意的：站点已经定了 SQLite，
/// 配成 `postgres://` 说明配置写错了，早失败比连错库好。
pub fn validate_database_url(url: &str) -> AppResult<()> {
    if url.starts_with("sqlite://") || url.starts_with("sqlite:") {
        return Ok(());
    }

    Err(AppError::business_with(
        ErrorCode::ConfigInvalid,
        format!("不支持的 DATABASE_URL：{url}。本站只用 SQLite，请用 sqlite:// 开头的连接串"),
    ))
}

/// 建立连接池。
///
/// 连不上直接返回错误：后端没有数据库就没法工作，早失败比带病运行好。
pub async fn build_pool(config: &DatabaseConfig) -> Result<sqlx::SqlitePool, AppError> {
    validate_database_url(&config.url)?;

    let opts: SqliteConnectOptions = config
        .url
        .parse::<SqliteConnectOptions>()
        .map_err(|e| {
            AppError::business_with(
                ErrorCode::ConfigInvalid,
                format!("DATABASE_URL 解析失败：{e}"),
            )
        })?
        // SQLite 默认不会创建不存在的库文件。首次部署时数据库文件还不存在，
        // 不开这个开关站点就起不来。父目录仍需事先建好 —— 那是运维的事。
        .create_if_missing(true);

    // SQLite 写入是串行的，连接池开太大只会多占内存。
    // 单进程单实例的场景下，5 条连接足够。
    let pool = SqlitePoolOptions::new()
        .max_connections(config.max_connections.min(5))
        .acquire_timeout(Duration::from_secs(config.connect_timeout_secs))
        .connect_with(opts)
        .await
        .map_err(|e| {
            AppError::business_with(
                ErrorCode::DatabaseUnavailable,
                format!("数据库连接失败，请检查数据库文件路径与权限：{e}"),
            )
        })?;

    Ok(pool)
}

/// 健康检查：探一次数据库并测延迟。
pub async fn check_health(pool: &sqlx::SqlitePool) -> (bool, u64) {
    let started = std::time::Instant::now();
    let result = sqlx::query("SELECT 1").fetch_one(pool).await;
    let latency_ms = started.elapsed().as_millis() as u64;

    match result {
        Ok(_) => (true, latency_ms),
        Err(_) => (false, latency_ms),
    }
}

/// 探测数据库版本信息。仅用于日志，不对外暴露。
pub async fn log_database_info(pool: &sqlx::SqlitePool) {
    match sqlx::query("SELECT sqlite_version() AS v")
        .fetch_one(pool)
        .await
    {
        Ok(row) => {
            let v: String = row.try_get("v").unwrap_or_else(|_| "未知".to_string());
            tracing::info!(version = %v, "SQLite 已连接");
        }
        Err(e) => {
            tracing::info!(error = %e, "SQLite 已连接（无法获取版本信息）");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_sqlite_urls() {
        assert!(validate_database_url("sqlite://./test.db").is_ok());
        assert!(validate_database_url("sqlite://data/jid.db").is_ok());
        assert!(validate_database_url("sqlite:test.db").is_ok());
        assert!(validate_database_url("sqlite::memory:").is_ok());
    }

    #[test]
    fn rejects_postgres_urls() {
        let err = validate_database_url("postgres://u:p@host/db").unwrap_err();
        assert_eq!(err.code(), ErrorCode::ConfigInvalid);
        assert!(
            err.to_string().contains("sqlite://"),
            "错误文案应当告诉用户该用什么形式：{err}"
        );
    }

    #[test]
    fn rejects_unknown_schemes() {
        assert!(validate_database_url("mongodb://host/db").is_err());
        assert!(validate_database_url("").is_err());
        assert!(validate_database_url("/var/lib/jid.db").is_err());
    }

    #[test]
    fn rejects_postgresql_alias() {
        // `postgresql://` 也是 Postgres 的别名，一并拒绝。
        assert!(validate_database_url("postgresql://u:p@host/db").is_err());
    }
}
