//! JID Website 后端入口。

use jid_backend::config::Config;
use jid_backend::error::AppError;

#[tokio::main]
async fn main() {
    init_tracing();

    if let Err(e) = run().await {
        tracing::error!(error = %e, "启动失败");
        eprintln!("启动失败：{e}");
        std::process::exit(1);
    }
}

/// 加载配置。缺失时直接退出并说明缺哪一项。
async fn run() -> Result<(), AppError> {
    let config = Config::from_env().map_err(|e| {
        // 配置错误要在日志初始化之后打出来，日志系统这时就绪了
        tracing::error!(error = %e, "配置错误");
        AppError::Internal(e.to_string())
    })?;

    // 建连接池并跑迁移。数据库连不上直接失败，不带坏状态运行。
    let pool = jid_backend::db::build_pool(&config.database).await?;
    jid_backend::db::log_database_info(&pool).await;

    let dialect = jid_backend::db::detect_dialect(&config.database.url)?;
    jid_backend::db::migrate::run_migrations(&pool, dialect).await?;

    jid_backend::serve(config).await
}

/// 初始化日志。
fn init_tracing() {
    use tracing_subscriber::{fmt, prelude::*, EnvFilter};

    // 契约 §五：LOG_LEVEL 控制本项目日志级别，RUST_LOG 透传给底层库。
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,jid_backend=info"));

    tracing_subscriber::registry()
        .with(fmt::layer().with_target(true))
        .with(filter)
        .init();
}
