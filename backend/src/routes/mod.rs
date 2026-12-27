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
        )
        // 网盘访客侧。剪枝在 service 层完成（SQL 层的递归 CTE）
        .route("/drive/tree", get(handlers::drive::tree))
        .route("/drive/nodes/{id}/children", get(handlers::drive::children))
        // 访客节点详情。路径与 `/drive/nodes/{id}/children` 不冲突 ——
        // axum 按段数匹配，`{id}/children` 是两段，这里是一段。
        .route("/drive/nodes/{id}", get(handlers::drive::detail))
        .route("/drive/files/{id}/download", get(handlers::drive::download))
        .route("/drive/files/{id}/content", get(handlers::drive::content))
        // 单数规范地址（R-02 / §2.3），与复数存量地址共用同一 handler
        .route("/drive/file/{id}/download", get(handlers::drive::download))
        .route("/drive/file/{id}/content", get(handlers::drive::content))
        .route(
            "/drive/search",
            get(handlers::drive_admin::stage4::guest_search),
        )
        // 首页独立区块与聚合（H 系列）
        .route("/home/overview", get(handlers::home::overview))
        .route("/home/articles", get(handlers::home::articles))
        .route("/home/files", get(handlers::home::files))
        // 博客访客侧。可见性过滤在 service 层与 SQL 层完成。
        .route("/blog/articles", get(handlers::blog::guest::list_articles))
        .route(
            "/blog/articles/{id_or_slug}",
            get(handlers::blog::guest::article_detail),
        )
        .route(
            "/blog/articles/{id_or_slug}/neighbors",
            get(handlers::blog::guest::neighbor_articles),
        )
        .route(
            "/blog/categories",
            get(handlers::blog::guest::list_categories),
        )
        .route("/blog/tags", get(handlers::blog::guest::tag_cloud))
        .route("/blog/search", get(handlers::blog::guest::search));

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

    // 网盘后台。上传路由单独一层：请求体上限比素材大得多（默认 100 MiB）。
    //
    // 注意路由顺序：`/admin/drive/nodes/permissions` 必须注册在
    // `/admin/drive/nodes/{id}/permission` **之前** —— 否则 `{id}` 会把
    // `permissions` 当成节点 ID 吃掉，批量接口永远匹配不到。
    let drive_admin = Router::new()
        .route("/admin/drive/tree", get(handlers::drive_admin::tree))
        .route(
            "/admin/drive/nodes/{id}",
            get(handlers::drive_admin::detail),
        )
        .route(
            "/admin/drive/nodes/{id}/children",
            get(handlers::drive_admin::children),
        )
        .route(
            "/admin/drive/search",
            get(handlers::drive_admin::stage4::admin_search),
        )
        .route(
            "/admin/drive/nodes/{id}/markdown",
            get(handlers::drive_admin::stage4::read_markdown)
                .put(handlers::drive_admin::stage4::save_markdown),
        )
        .route(
            "/admin/drive/nodes/{id}/permission",
            axum::routing::put(handlers::drive_admin::set_permission),
        )
        .route(
            "/admin/drive/nodes/{id}/location",
            axum::routing::put(handlers::drive_admin::move_node),
        )
        .route(
            "/admin/drive/nodes/{id}",
            axum::routing::put(handlers::drive_admin::rename),
        )
        .route(
            "/admin/drive/nodes/{id}",
            axum::routing::delete(handlers::drive_admin::delete),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::handle,
        ));

    // 批量权限设置。**必须独立成一个 router** ——
    // 与 `/nodes/{id}/permission` 路径前缀相同但方法不同，
    // 放在同一个 router 里 axum 会把它们判成冲突。
    let drive_permission_batch = Router::new()
        .route(
            "/admin/drive/nodes/permissions",
            axum::routing::put(handlers::drive_admin::set_permissions_batch),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::handle,
        ));

    // 网盘上传：请求体上限单独提高。
    let drive_upload = Router::new()
        .route(
            "/admin/drive/nodes/{id}/upload",
            post(handlers::drive_admin::upload),
        )
        .layer(axum::extract::DefaultBodyLimit::max(
            state.config().drive_upload_body_limit(),
        ))
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::handle,
        ));

    // 新建文件夹。
    let drive_create = Router::new()
        .route(
            "/admin/drive/nodes",
            post(handlers::drive_admin::create_dir),
        )
        .route(
            "/admin/drive/media-dirs",
            post(handlers::drive_admin::stage4::ensure_media_dirs),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::handle,
        ));

    // 媒体引用维护（R-07 脏引用清理与引用明细）。
    let media_ref_admin = Router::new()
        .route(
            "/admin/media/cleanup-refs",
            post(handlers::media_ref::cleanup_refs),
        )
        .route(
            "/admin/media/nodes/{id}/refs",
            get(handlers::media_ref::node_refs),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::handle,
        ));

    // 博客后台。
    //
    // ⚠️ **路由顺序要紧**：`/admin/blog/articles/views/reset` 必须注册在
    // `/admin/blog/articles/{id}` **之前** —— 否则 `{id}` 会把 `views` 当成
    // 文章 ID 吃掉，"全部清零"永远匹配不到。
    //
    // 同理 `/admin/blog/articles/batch` 必须在 `{id}` 之前。
    // 本地 Markdown 推送：multipart 解析，放宽请求体上限。
    let markdown_push = Router::new()
        .route(
            "/admin/blog/articles/parse-markdown",
            post(handlers::blog::markdown_push::parse_markdown),
        )
        .layer(axum::extract::DefaultBodyLimit::max(
            middleware::body_limit::MULTIPART_MAX_BODY_BYTES,
        ))
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::handle,
        ));

    let blog_admin = Router::new()
        // ---- 文章：批量与固定路径 ----
        .route(
            "/admin/blog/articles/batch",
            post(handlers::blog::admin_article::batch_articles),
        )
        .route(
            "/admin/blog/articles/import-markdown",
            post(handlers::blog::markdown_push::import_markdown),
        )
        .route(
            "/admin/blog/articles/views/reset",
            post(handlers::blog::admin_article::reset_all_view_counts),
        )
        // ---- 文章：单篇操作 ----
        .route(
            "/admin/blog/articles/{id}",
            get(handlers::blog::admin_article::article_detail)
                .put(handlers::blog::admin_article::update_article)
                .delete(handlers::blog::admin_article::delete_article),
        )
        .route(
            "/admin/blog/articles/{id}/visibility",
            axum::routing::put(handlers::blog::admin_article::change_visibility),
        )
        .route(
            "/admin/blog/articles/{id}/top",
            axum::routing::put(handlers::blog::admin_article::set_top),
        )
        .route(
            "/admin/blog/articles/{id}/views/reset",
            post(handlers::blog::admin_article::reset_view_count),
        )
        // ---- 分类 ----
        .route(
            "/admin/blog/categories",
            get(handlers::blog::admin_taxonomy::list_categories)
                .post(handlers::blog::admin_taxonomy::create_category),
        )
        .route(
            "/admin/blog/categories/{id}",
            axum::routing::put(handlers::blog::admin_taxonomy::update_category)
                .delete(handlers::blog::admin_taxonomy::delete_category),
        )
        .route(
            "/admin/blog/categories/{id}/delete-preview",
            get(handlers::blog::admin_taxonomy::preview_category_delete),
        )
        // ---- 标签 ----
        .route(
            "/admin/blog/tags",
            get(handlers::blog::admin_taxonomy::list_tags)
                .post(handlers::blog::admin_taxonomy::create_tag),
        )
        .route(
            "/admin/blog/tags/{id}",
            axum::routing::put(handlers::blog::admin_taxonomy::update_tag)
                .delete(handlers::blog::admin_taxonomy::delete_tag),
        )
        .route(
            "/admin/blog/tags/{id}/delete-preview",
            get(handlers::blog::admin_taxonomy::preview_tag_delete),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::handle,
        ));

    // 后台文章列表。**必须单独一个 router** ——
    // `/admin/blog/articles` 与 `/admin/blog/articles/batch` 前缀相同但方法不同，
    // 放在同一个 router 里 axum 会把它们判成冲突。
    let blog_admin_list = Router::new()
        .route(
            "/admin/blog/articles",
            get(handlers::blog::admin_article::list_articles),
        )
        .route(
            "/admin/blog/articles",
            post(handlers::blog::admin_article::create_article),
        )
        .route_layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::handle,
        ));

    Router::new()
        .merge(public)
        .merge(admin)
        .merge(site_asset_upload)
        .merge(drive_admin)
        .merge(drive_permission_batch)
        .merge(drive_upload)
        .merge(drive_create)
        .merge(media_ref_admin)
        .merge(markdown_push)
        .merge(blog_admin)
        .merge(blog_admin_list)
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
