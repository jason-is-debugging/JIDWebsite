//! JID Website 后端。
//!
//! 分层：`routes` → `handlers` → `services` → `repositories` → `models`。
//! 权限校验集中在 service 层。

pub mod config;
pub mod error;
pub mod response;

pub mod middleware;
pub mod models;
pub mod repositories;
pub mod services;

pub mod handlers;
pub mod routes;

pub mod db;
pub mod state;

/// 运维命令行工具的共享逻辑。
///
/// 只有 `reset-admin` 这个 bin 用得到，但逻辑放在 lib 里才能写单测
/// （bin 里的代码没法被集成测试引用）。
pub mod admin_ops;

use std::net::SocketAddr;

use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use tower_http::trace::TraceLayer;

use crate::config::Config;
use crate::error::AppError;

/// 构建应用路由。
///
/// 中间件顺序按契约 §四：request_id → logger → cors → body_limit → timeout → 路由。
pub fn build_router(config: &Config, state: crate::state::AppState) -> Router {
    let api_routes = routes::api_router(state.clone());

    let app = Router::new()
        // API 路由单独嵌套，并给它自己的 fallback：
        // `/api` 下没命中的路径返回 JSON 错误，不会掉进前端的 SPA 回退。
        .nest("/api", api_routes)
        .merge(
            Router::new()
                .route("/sitemap.xml", get(handlers::home::sitemap))
                .route("/robots.txt", get(handlers::home::robots))
                .with_state(state.clone()),
        )
        .layer(axum::middleware::from_fn(middleware::request_id::handle))
        .layer(axum::middleware::from_fn(middleware::logging::handle))
        .layer(axum::middleware::from_fn(middleware::error_handler::handle))
        .layer(cors_layer(config))
        .layer(axum::middleware::from_fn(middleware::body_limit::handle))
        .layer(axum::middleware::from_fn(middleware::timeout::handle));

    // 静态资源：存在才挂载，缺失时给出明确提示而不是 404 让人一头雾水。
    //
    // SPA 回退只接管非 API、非 SEO 路径，否则会把 `/api/*` 与
    // `/sitemap.xml`、`/robots.txt` 的 404 吞掉。
    // 静态资源：存在才挂载；未命中时由 fallback 区分 API / SEO / 前端页面。
    let app = if config.static_dir_exists() {
        let index_path = config.static_dir.join("index.html");
        app.fallback(move |request: axum::extract::Request| {
            let index_path = index_path.clone();
            async move { spa_fallback(request, index_path).await }
        })
    } else {
        tracing::warn!(
            dir = %config.static_dir.display(),
            "静态资源目录不存在，前端路由将由后端返回 404；开发期请用 Vite 代理"
        );
        app.fallback(move |request: axum::extract::Request| async move {
            not_built_handler(request).await
        })
    };

    app.layer(TraceLayer::new_for_http())
}

/// 判断路径是不是 API 请求。
fn is_api_path(path: &str) -> bool {
    path == "/api" || path.starts_with("/api/")
}

/// SEO 路由也不能走 SPA 回退。
fn is_seo_path(path: &str) -> bool {
    matches!(path, "/sitemap.xml" | "/robots.txt")
}

/// SPA 回退：未匹配到静态文件时返回 `index.html`，交给前端路由处理。
///
/// `/api` 前缀的路径不走这里 —— 接口没命中应该返回 JSON 错误，不是前端页面。
async fn spa_fallback(
    request: axum::extract::Request,
    index_path: std::path::PathBuf,
) -> axum::response::Response {
    let path = request.uri().path();
    if is_api_path(path) {
        return crate::routes::api_not_found_response().await;
    }
    if is_seo_path(path) {
        return AppError::business(crate::error::ErrorCode::ResourceNotVisible).into_response();
    }

    match tokio::fs::read(&index_path).await {
        Ok(bytes) => (
            [(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")],
            bytes,
        )
            .into_response(),
        Err(e) => {
            tracing::error!(error = %e, "读取 index.html 失败");
            AppError::business(crate::error::ErrorCode::StaticAssetMissing).into_response()
        }
    }
}

/// 前端未构建时的兜底响应。
async fn not_built_handler(request: axum::extract::Request) -> axum::response::Response {
    let path = request.uri().path();
    if is_api_path(path) {
        return crate::routes::api_not_found_response().await;
    }
    AppError::business(crate::error::ErrorCode::StaticAssetMissing).into_response()
}

/// CORS 层。`allow_credentials = true` 是 Cookie 通道的必要条件。
fn cors_layer(config: &Config) -> tower_http::cors::CorsLayer {
    use tower_http::cors::{AllowOrigin, CorsLayer};

    // 白名单里每个来源都要解析成合法 HeaderValue；有一个非法就整体降级为单来源，
    // 避免整个 CORS 层行为不可预测。
    let mut parsed: Vec<axum::http::HeaderValue> = Vec::new();
    for origin in &config.allowed_origins {
        match origin.parse::<axum::http::HeaderValue>() {
            Ok(v) => parsed.push(v),
            Err(e) => {
                tracing::error!(error = %e, origin = %origin, "APP_ORIGIN 不是合法的 HeaderValue");
            }
        }
    }

    let allow_origin = match parsed.len() {
        0 => AllowOrigin::exact(axum::http::HeaderValue::from_static(
            "http://localhost:5173",
        )),
        1 => AllowOrigin::exact(parsed.remove(0)),
        _ => AllowOrigin::list(parsed),
    };

    CorsLayer::new()
        .allow_origin(allow_origin)
        .allow_credentials(true)
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::PATCH,
            axum::http::Method::DELETE,
            axum::http::Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::AUTHORIZATION,
            axum::http::header::CONTENT_TYPE,
            axum::http::header::ACCEPT,
            axum::http::HeaderName::from_static("x-request-id"),
        ])
        .expose_headers([
            axum::http::HeaderName::from_static("x-request-id"),
            axum::http::HeaderName::from_static("x-response-time-ms"),
        ])
}

/// 启动服务。
pub async fn serve(config: Config) -> Result<(), AppError> {
    let addr: SocketAddr = config.server_addr;
    let pool = crate::db::build_pool(&config.database).await?;
    let state = crate::state::AppState::new(pool.clone(), config.clone());

    // 启动时清理过期会话，避免表里堆垃圾。
    use crate::repositories::SessionRepository;

    match crate::repositories::sqlx::SqlxSessionRepository::new(pool.clone())
        .purge_expired_sessions()
        .await
    {
        Ok(n) if n > 0 => tracing::info!(count = n, "清理过期会话完成"),
        Ok(_) => {}
        Err(e) => tracing::warn!(error = %e, "清理过期会话失败，不影响启动"),
    }

    // 环境变量建号：有就跳过，不覆盖已有账号的密码。
    if let Some(admin) = &config.bootstrap_admin {
        crate::services::setup::ensure_bootstrap_admin(&pool, admin).await?;
    }

    // 准备网盘存储根 —— 详见 [`prepare_drive_storage`]。
    prepare_drive_storage(&state).await?;

    // 建 FTS5 全文索引。
    //
    // ⚠️ **在启动时做，不在迁移里**（数据模型 §5.5.2 / 冲突记录 B-66）——
    // sqlx 的 migrator 遇一个失败迁移会卡住整个迁移状态，
    // 而 FTS5 是 SQLite 的可选编译期扩展。
    //
    // 失败不阻断启动 —— 降级到 LIKE 模式后搜索照样能用。
    if crate::services::blog::fts::setup(&pool).await {
        tracing::info!("博客搜索已启用 FTS5 全文索引");
    } else {
        tracing::warn!("博客搜索使用 LIKE 模糊匹配模式");
    }

    // 清理素材上传留下的半截临时文件。
    //
    // 上传中途进程被杀（SIGKILL / 断电）时 RAII 守卫不会执行，
    // 临时文件会留在磁盘上。启动时扫一遍，避免磁盘被垃圾填满。
    //
    // 只清"今天"这个目录 —— 按日期分目录存放，昨天的残留留给运维处理，
    // 免得启动时扫全盘拖慢启动。
    cleanup_stale_uploads(&config).await;

    let app = build_router(&config, state);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| AppError::Internal(format!("监听 {addr} 失败：{e}")))?;

    tracing::info!(addr = %addr, "JID Website 后端已启动");

    // `ConnectInfo` —— 让 handler 能拿到对端 IP。
    //
    // 阅读量去重要用 IP 作为因子之一（数据模型 §2.5.2），
    // 拿不到 IP 时代理层会退化成"所有人共享代理 IP"，去重完全失效。
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .map_err(|e| AppError::Internal(format!("服务运行失败：{e}")))
}

/// 准备网盘存储根。
///
/// 做两件事：
///
/// 1. 建出磁盘上的存储根 `STORAGE_DIR/drive/`。
/// 2. 确保数据库里有根节点。
///
/// **失败必须让启动失败** —— 磁盘不可写时带着坏状态跑起来，
/// 管理员第一次建目录就会撞 500，而错误现场早就跑到请求日志里了。
/// 宁可启动就崩，错误信息还留在启动日志里。
///
/// 单独成函数是为了能测：启动流程里的调用点写错了，
/// 光看代码不容易发现 —— 这个 bug 就是这么溜过去的。
pub async fn prepare_drive_storage(state: &crate::state::AppState) -> Result<(), AppError> {
    let root_id = state
        .drive_service()
        .ensure_ready()
        .await
        .map_err(|e| AppError::Internal(format!("网盘存储初始化失败：{e}")))?;

    tracing::info!(root_id, "网盘存储根已就绪");
    Ok(())
}

/// 清理素材上传残留的临时文件。
///
/// 失败不影响启动 —— 清理垃圾是尽力而为的事，不该让站点起不来。
async fn cleanup_stale_uploads(config: &Config) {
    use crate::services::site_asset;
    use crate::services::site_asset_storage;
    use chrono::Datelike;

    let now = chrono::Utc::now();
    let rel_dir = format!("{:04}/{:02}/{:02}", now.year(), now.month(), now.day());

    let dir = config
        .storage_dir
        .join(site_asset::SITE_ASSET_SUBDIR)
        .join(&rel_dir);

    site_asset_storage::cleanup_stale_temp_files(&dir).await;
}

/// 优雅退出信号。
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("注册 Ctrl+C 处理器失败");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("注册 SIGTERM 处理器失败")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("收到退出信号，开始优雅关闭");
}
