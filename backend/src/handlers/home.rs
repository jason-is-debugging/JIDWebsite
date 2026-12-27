//! 首页与 SEO 接口（H 系列 / O-01 / O-02）。
//!
//! 首页两个区块**独立查询、独立失败隔离** —— 一方失败不影响另一方。
//! `sitemap.xml` / `robots.txt` 按站点配置生成，不返回统一 JSON 包装。

use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::state::AppState;

/// `GET /api/home/overview`
///
/// 公开。首页聚合：最新博客 + 最新公开文件，条数与显隐由已发布站点配置控制。
pub async fn overview(State(state): State<AppState>) -> impl IntoResponse {
    let blog = state.blog_service();
    let drive = state.drive_service();
    let home = crate::services::home::home_settings(blog).await;

    let (blog_block, drive_block) = tokio::join!(
        crate::services::home::latest_blog_block(blog, &home),
        crate::services::home::latest_drive_block(drive, &home)
    );

    let data = OverviewResponse {
        blog: blog_block,
        drive: drive_block,
    };
    crate::response::ApiResponse::ok(data)
}

/// 首页聚合响应。
#[derive(Debug, Serialize)]
pub struct OverviewResponse {
    pub blog: crate::services::home::HomeBlogBlock,
    pub drive: crate::services::home::HomeDriveBlock,
}

/// `GET /api/home/articles`
///
/// 公开。独立的最新博客区块，供前端单独请求（失败隔离）。
pub async fn articles(State(state): State<AppState>) -> impl IntoResponse {
    let blog = state.blog_service();
    let home = crate::services::home::home_settings(blog).await;
    crate::response::ApiResponse::ok(crate::services::home::latest_blog_block(blog, &home).await)
}

/// `GET /api/home/files`
///
/// 公开。独立的最新公开文件区块，供前端单独请求（失败隔离）。
pub async fn files(State(state): State<AppState>) -> impl IntoResponse {
    let drive = state.drive_service();
    let home = crate::services::home::home_settings(state.blog_service()).await;
    crate::response::ApiResponse::ok(crate::services::home::latest_drive_block(drive, &home).await)
}

/// `GET /sitemap.xml`
///
/// 公开。自动生成公开文章 URL 列表。
pub async fn sitemap(State(state): State<AppState>) -> Response {
    let origin = state
        .config()
        .allowed_origins
        .first()
        .map(String::as_str)
        .unwrap_or("http://localhost:5173")
        .trim_end_matches('/')
        .to_string();
    let pairs = match state.blog_service().repo().list_public_slugs().await {
        Ok(p) => p,
        Err(e) => {
            tracing::error!(error = %e, "生成 sitemap 失败");
            return (StatusCode::INTERNAL_SERVER_ERROR, "sitemap unavailable").into_response();
        }
    };

    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    xml.push_str(&format!(
        "  <url><loc>{origin}/</loc><changefreq>daily</changefreq><priority>1.0</priority></url>\n"
    ));
    for (_, slug, updated) in pairs {
        let lastmod = updated
            .as_deref()
            .map(|s| s.chars().take(10).collect::<String>())
            .unwrap_or_default();
        xml.push_str(&format!(
            "  <url><loc>{origin}/blog/{slug}</loc>{}</url>\n",
            if lastmod.is_empty() {
                String::new()
            } else {
                format!("<lastmod>{lastmod}</lastmod>")
            }
        ));
    }
    xml.push_str("</urlset>\n");

    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/xml; charset=utf-8")],
        xml,
    )
        .into_response()
}

/// `GET /robots.txt`
///
/// 公开。允许抓取前台，禁止抓取后台与接口路径。
pub async fn robots(State(state): State<AppState>) -> Response {
    let origin = state
        .config()
        .allowed_origins
        .first()
        .map(String::as_str)
        .unwrap_or("http://localhost:5173")
        .trim_end_matches('/')
        .to_string();
    let body = format!(
        "User-agent: *\nAllow: /\nDisallow: /admin\nDisallow: /api/\nSitemap: {origin}/sitemap.xml\n"
    );
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        body,
    )
        .into_response()
}
