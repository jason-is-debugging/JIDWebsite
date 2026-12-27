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
        .create_if_missing(true)
        // 写锁冲突时等多久再放弃。SQLite 默认**不等待**，任何写锁竞争
        // 都立刻返回 SQLITE_BUSY —— 生产环境实测 20 个并发发布有 12 个
        // 直接 503。给 10 秒让写者排队，前提是写请求本身都很短。
        .busy_timeout(Duration::from_secs(10))
        // WAL（预写日志）：读写不再互相阻塞，写者可以边写边读。
        // 不开 WAL 时 SQLite 用 DELETE 日志模式，读写互斥，
        // 并发写会直接撞上 SQLITE_BUSY。
        //
        // **WAL 是数据库文件的持久化属性**，写进文件头：一旦转成 WAL，
        // 之后所有打开这个库的连接都是 WAL 模式，不用每次重新设置。
        // 对已存在的库文件，SQLite 会在首次以 WAL 模式打开时自动转换；
        // 转换需要能对库文件所在目录加写锁（生产库在 /opt/jid/data，
        // 部署单元的 ReadWritePaths 已包含该目录）。
        .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal);

    // SQLite 写入是串行的，连接池开太大只会多占内存。
    // 单进程单实例的场景下，5 条连接足够。
    let pool = SqlitePoolOptions::new()
        // `.min(5)` 是硬上限：SQLite 的写入是串行的，开再多连接也只是
        // 多占内存排队。环境变量 `DATABASE_MAX_CONNECTIONS` 调高无效 ——
        // 读代码时容易误解成"跟着环境变量走"，所以在这里写死。
        .max_connections(config.max_connections.min(5))
        .acquire_timeout(Duration::from_secs(config.connect_timeout_secs))
        // **每个连接都要开外键约束**。
        //
        // SQLite 的 `PRAGMA foreign_keys` **默认是关闭的**，而且它是
        // **按连接**的设置，不是数据库文件的属性 —— 连接池里的每条
        // 连接都得单独设一次。
        //
        // 不开的后果：`drive_node` 的自引用外键、`article.category_id`
        // 指向 `category.id`、`article_tag` 的双向外键**全部形同虚设** ——
        // 删分类不会置空文章的 `category_id`，绑标签可以指向不存在的文章。
        // 阶段三数据模型 §三 明确要求这一句。
        .after_connect(|conn, _meta| {
            Box::pin(async move {
                sqlx::query("PRAGMA foreign_keys = ON;")
                    .execute(conn)
                    .await?;
                Ok(())
            })
        })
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
