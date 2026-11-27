//! 数据库接入。
//!
//! 数据库是外部独立安装的服务（契约 §六 B-01）。连接串走 `DATABASE_URL`，
//! 方言由连接串的 scheme 决定。
//!
//! 连不上时启动直接失败并说清原因，不带着坏状态往下跑。

use std::time::Duration;

use sqlx::Row;

use crate::config::DatabaseConfig;
use crate::error::{AppError, AppResult, ErrorCode};

pub mod migrate;
pub mod time;

/// 支持的数据库方言。
///
/// 自己定义而不是用 `sqlx::any::AnyKind`（后者已废弃），
/// 也让"产品待定"这件事在代码里显式可见。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialect {
    Postgres,
    Sqlite,
}

impl Dialect {
    /// 方言对应的迁移子目录名。
    pub fn migration_dir(self) -> &'static str {
        match self {
            Dialect::Postgres => "postgres",
            Dialect::Sqlite => "sqlite",
        }
    }
}

/// 根据连接串判断数据库方言。
pub fn detect_dialect(url: &str) -> AppResult<Dialect> {
    if url.starts_with("postgres://") || url.starts_with("postgresql://") {
        Ok(Dialect::Postgres)
    } else if url.starts_with("sqlite://") || url.starts_with("sqlite:") {
        Ok(Dialect::Sqlite)
    } else {
        Err(AppError::business_with(
            ErrorCode::ConfigInvalid,
            format!("不支持的 DATABASE_URL 方言：{url}"),
        ))
    }
}

/// 建立连接池。
///
/// 连不上直接返回错误：后端没有数据库就没法工作，早失败比带病运行好。
///
/// 用 `AnyPoolOptions` + `AnyConnectOptions`：驱动由连接串的 scheme 自动分派，
/// 数据库产品换掉时这里不用改代码。
pub async fn build_pool(config: &DatabaseConfig) -> Result<sqlx::AnyPool, AppError> {
    // `Any` 驱动是运行时分派的，用之前要先注册。
    sqlx::any::install_default_drivers();

    // 先自己判一次方言：不认识的 scheme 直接报错，别让驱动层抛含糊的错误。
    detect_dialect(&config.url)?;

    let opts: sqlx::any::AnyConnectOptions = config
        .url
        .parse()
        .map_err(|e| {
            AppError::business_with(ErrorCode::ConfigInvalid, format!("DATABASE_URL 解析失败：{e}"))
        })?;

    let pool = sqlx::any::AnyPoolOptions::new()
        .max_connections(config.max_connections)
        .acquire_timeout(Duration::from_secs(config.connect_timeout_secs))
        .connect_with(opts)
        .await
        .map_err(|e| {
            AppError::business_with(
                ErrorCode::DatabaseUnavailable,
                format!("数据库连接失败，请检查数据库服务：{e}"),
            )
        })?;

    Ok(pool)
}

/// 健康检查：探一次数据库并测延迟。
pub async fn check_health(pool: &sqlx::AnyPool) -> (bool, u64) {
    let started = std::time::Instant::now();
    let result = sqlx::query("SELECT 1").fetch_one(pool).await;
    let latency_ms = started.elapsed().as_millis() as u64;

    match result {
        Ok(_) => (true, latency_ms),
        Err(_) => (false, latency_ms),
    }
}

/// 探测数据库版本信息。仅用于日志，不对外暴露。
pub async fn log_database_info(pool: &sqlx::AnyPool) {
    match sqlx::query("SELECT version() AS v").fetch_one(pool).await {
        Ok(row) => {
            let v: String = row.try_get("v").unwrap_or_else(|_| "未知".to_string());
            tracing::info!(version = %v, "数据库已连接");
        }
        Err(e) => {
            // 部分方言（如 SQLite）不支持 version()，不是错误
            tracing::info!(error = %e, "数据库已连接（无法获取版本信息）");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_postgres_urls() {
        assert_eq!(
            detect_dialect("postgres://u:p@host/db").unwrap(),
            Dialect::Postgres
        );
        assert_eq!(
            detect_dialect("postgresql://u:p@host/db").unwrap(),
            Dialect::Postgres
        );
    }

    #[test]
    fn detects_sqlite_urls() {
        assert_eq!(
            detect_dialect("sqlite://./test.db").unwrap(),
            Dialect::Sqlite
        );
    }

    #[test]
    fn unknown_dialect_is_rejected() {
        let err = detect_dialect("mongodb://host/db").unwrap_err();
        assert_eq!(err.code(), ErrorCode::ConfigInvalid);
    }

    #[test]
    fn empty_url_is_rejected() {
        assert!(detect_dialect("").is_err());
    }

    #[test]
    fn dialects_map_to_distinct_migration_dirs() {
        assert_ne!(
            Dialect::Postgres.migration_dir(),
            Dialect::Sqlite.migration_dir()
        );
    }
}
