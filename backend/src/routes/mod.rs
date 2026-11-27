//! 路由注册。
//!
//! 全部业务接口以 `/api` 开头（契约 §1.1）。
//! 后台接口统一挂 auth + origin_guard 中间件。

use axum::routing::{get, post};
use axum::Router;

use crate::error::{AppError, ErrorCode};
use crate::handlers;
use crate::middleware;
use crate::state::AppState;

/// 构建 `/api` 路由。
///
/// 挂在 `/api` 前缀下，`/api` 内部没有单独的 fallback —— 未命中的路径
/// 交给外层的 API 回退处理，保证返回 JSON 而不是前端页面。
pub fn api_router(state: AppState) -> Router {
    // 公开接口
    let public = Router::new()
        .route("/health", get(handlers::health::health))
        .route("/setup/status", get(handlers::setup::status))
        .route("/setup/admin", post(handlers::setup::create_admin))
        .route("/auth/login", post(handlers::auth::login))
        .route("/site-config", get(handlers::site_config::get_published))
        // 站点素材读取：公开，且是全站唯一成功响应不是 JSON 包装的接口
        .route(
            "/site-assets/{*path}",
            get(handlers::site_assets::read_asset),
        );

    // 后台接口：需管理员
    let admin = Router::new()
        .route("/auth/logout", post(handlers::auth::logout))
        .route("/auth/me", get(handlers::auth::me))
        .route(
            "/admin/site-config",
            get(handlers::site_config::get_draft).put(handlers::site_config::save_draft),
        )
        .route(
            "/admin/site-config/publish",
            post(handlers::site_config::publish),
        )
        .route(
            "/admin/site-config/reset",
            post(handlers::site_config::reset_draft),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::handle,
        ));

    // 素材上传单独一层：提高 `Multipart` 的请求体上限。
    //
    // `Multipart` 默认只允许 2 MiB，素材接口要能传 5 MiB（契约 §3.6.1）。
    // 真正的素材大小上限由 `SITE_ASSET_MAX_SIZE` 在流式落盘时判断 ——
    // 这里只保证解析器不会先把请求掐掉。
    let site_asset_upload = Router::new()
        .route("/admin/site-assets", post(handlers::site_assets::upload))
        .layer(axum::extract::DefaultBodyLimit::max(
            middleware::body_limit::MULTIPART_MAX_BODY_BYTES,
        ))
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::handle,
        ));

    Router::new()
        .merge(public)
        .merge(admin)
        .merge(site_asset_upload)
        .with_state(state.clone())
        // 来源校验挂在整个 `/api` 路由上（契约 §4.1）：
        // 公开的写接口（setup/admin、auth/login）同样要校验，
        // 否则会留下"初始化抢夺"与"登录 CSRF"两个口子。
        // 中间件内部按方法跳过 GET/HEAD/OPTIONS，读接口不受影响。
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::origin_guard::handle,
        ))
}

/// API 路径不存在的响应。
///
/// 契约 §1.2：接口失败也是统一响应体，前端不用写 N 种判断。
pub async fn api_not_found() -> AppError {
    AppError::business_with(ErrorCode::ResourceNotVisible, "接口不存在")
}

/// API 路径不存在时的 HTTP 响应。
///
/// 供全局 SPA 回退调用，保证 `/api` 前缀的请求不会拿到前端页面。
pub async fn api_not_found_response() -> axum::response::Response {
    use axum::response::IntoResponse;

    api_not_found().await.into_response()
}
