//! 站点配置接口。
//!
//! 前台读已发布版本，后台读写草稿。

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, ErrorCode};
use crate::models::{HomeSettings, SiteConfigContent, SocialLink, SocialLinkKind};
use crate::response::ApiResponse;
use crate::services::config_service;
use crate::state::AppState;

/// 已发布配置的响应体。
#[derive(Debug, Serialize)]
pub struct PublishedConfigResponse {
    pub version: i32,
    /// 固定 `published`。
    pub status: &'static str,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub site_name: String,
    pub logo_url: Option<String>,
    pub avatar_url: Option<String>,
    /// Logo 指向的网盘节点 ID。有值时 `logo_url` 是算出来的地址。
    pub logo_node_id: Option<i64>,
    /// 头像指向的网盘节点 ID。有值时 `avatar_url` 是算出来的地址。
    pub avatar_node_id: Option<i64>,
    pub slogan: Option<String>,
    pub seo_description: Option<String>,
    pub footer_copyright: Option<String>,
    pub icp_number: Option<String>,
    pub about_md: Option<String>,
    pub email: Option<String>,
    /// 只含 `enabled=true` 的项，按 `sort_order` 升序。
    pub social_links: Vec<SocialLink>,
    pub home: HomeSettings,
}

/// 草稿配置的响应体。
#[derive(Debug, Serialize)]
pub struct DraftConfigResponse {
    pub version: i32,
    /// 固定 `draft`。
    pub status: &'static str,
    /// `published` = 从已发布版本派生；`draft` = 有独立编辑内容。
    pub source: &'static str,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub site_name: String,
    pub logo_url: Option<String>,
    pub avatar_url: Option<String>,
    /// Logo 指向的网盘节点 ID。有值时 `logo_url` 是算出来的地址。
    pub logo_node_id: Option<i64>,
    /// 头像指向的网盘节点 ID。有值时 `avatar_url` 是算出来的地址。
    pub avatar_node_id: Option<i64>,
    pub slogan: Option<String>,
    pub seo_description: Option<String>,
    pub footer_copyright: Option<String>,
    pub icp_number: Option<String>,
    pub about_md: Option<String>,
    pub email: Option<String>,
    /// 含 `enabled=false` 的项，供后台编辑。
    pub social_links: Vec<SocialLink>,
    pub home: HomeSettings,
    /// 草稿与线上是否有实质差异。
    pub has_unpublished_changes: bool,
}

/// 保存草稿的请求体。整表覆盖，PUT 语义。
#[derive(Debug, Deserialize)]
pub struct SaveDraftRequest {
    pub site_name: String,
    #[serde(default)]
    pub logo_url: Option<String>,
    #[serde(default)]
    pub avatar_url: Option<String>,
    /// Logo 指向的网盘节点 ID。阶段二新增的可选字段（数据模型 §2.6）。
    #[serde(default)]
    pub logo_node_id: Option<i64>,
    /// 头像指向的网盘节点 ID。阶段二新增的可选字段。
    #[serde(default)]
    pub avatar_node_id: Option<i64>,
    #[serde(default)]
    pub slogan: Option<String>,
    #[serde(default)]
    pub seo_description: Option<String>,
    #[serde(default)]
    pub footer_copyright: Option<String>,
    #[serde(default)]
    pub icp_number: Option<String>,
    #[serde(default)]
    pub about_md: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub social_links: Vec<SocialLink>,
    #[serde(default)]
    pub home: HomeSettingsPayload,
}

/// 首页设置的请求体。缺失字段用默认值。
#[derive(Debug, Deserialize)]
pub struct HomeSettingsPayload {
    #[serde(default = "default_true")]
    pub show_blog: bool,
    #[serde(default = "default_true")]
    pub show_drive: bool,
    #[serde(default = "default_count")]
    pub blog_count: i32,
    #[serde(default = "default_count")]
    pub drive_count: i32,
}

fn default_true() -> bool {
    true
}

fn default_count() -> i32 {
    5
}

impl Default for HomeSettingsPayload {
    fn default() -> Self {
        let d = HomeSettings::default();
        Self {
            show_blog: d.show_blog,
            show_drive: d.show_drive,
            blog_count: d.blog_count,
            drive_count: d.drive_count,
        }
    }
}

impl From<HomeSettingsPayload> for HomeSettings {
    fn from(p: HomeSettingsPayload) -> Self {
        Self {
            show_blog: p.show_blog,
            show_drive: p.show_drive,
            blog_count: p.blog_count,
            drive_count: p.drive_count,
        }
    }
}

/// 保存草稿的响应。
#[derive(Debug, Serialize)]
pub struct SaveDraftResponse {
    pub version: i32,
    /// 固定 `draft`。
    pub status: &'static str,
    pub saved_at: chrono::DateTime<chrono::Utc>,
    pub has_unpublished_changes: bool,
}

/// 发布的响应。
#[derive(Debug, Serialize)]
pub struct PublishResponse {
    pub version: i32,
    /// 固定 `published`。
    pub status: &'static str,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// 放弃草稿的响应。
#[derive(Debug, Serialize)]
pub struct ResetDraftResponse {
    pub version: i32,
    /// 固定 `draft`。
    pub status: &'static str,
    pub source: &'static str,
    pub reset_at: chrono::DateTime<chrono::Utc>,
}

/// `GET /api/site-config`
///
/// 公开。未发布时返回 404 + `10003`。
pub async fn get_published(State(state): State<AppState>) -> Result<Response, AppError> {
    let config = state.site_config_service().published().await?;

    let data = PublishedConfigResponse {
        version: config.version,
        status: "published",
        published_at: config.published_at,
        updated_at: config.updated_at,
        site_name: config.content.site_name.clone(),
        logo_url: config.content.logo_url.clone(),
        avatar_url: config.content.avatar_url.clone(),
        logo_node_id: config.content.logo_node_id,
        avatar_node_id: config.content.avatar_node_id,
        slogan: config.content.slogan.clone(),
        seo_description: config.content.seo_description.clone(),
        footer_copyright: config.content.footer_copyright.clone(),
        icp_number: config.content.icp_number.clone(),
        about_md: config.content.about_md.clone(),
        email: config.content.email.clone(),
        social_links: config_service::visible_links(&config.content.social_links),
        home: config.content.home,
    };

    let mut response = (StatusCode::OK, ApiResponse::ok(data)).into_response();

    // 前台配置可以短缓存，减少重复请求。
    response.headers_mut().insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("public, max-age=60"),
    );

    Ok(response)
}

/// `GET /api/admin/site-config`
///
/// 需管理员。返回草稿；草稿不存在时派生自已发布版本。
pub async fn get_draft(State(state): State<AppState>) -> Result<Response, AppError> {
    let draft = state.site_config_service().draft().await?;
    let source = state.site_config_service().draft_source().await?;

    let has_changes = match state.site_config_service().published().await {
        Ok(published) => {
            config_service::has_unpublished_changes(&draft.content, &published.content)
        }
        Err(_) => true,
    };

    let data = DraftConfigResponse {
        version: draft.version,
        status: "draft",
        source,
        published_at: None,
        updated_at: draft.updated_at,
        site_name: draft.content.site_name.clone(),
        logo_url: draft.content.logo_url.clone(),
        avatar_url: draft.content.avatar_url.clone(),
        logo_node_id: draft.content.logo_node_id,
        avatar_node_id: draft.content.avatar_node_id,
        slogan: draft.content.slogan.clone(),
        seo_description: draft.content.seo_description.clone(),
        footer_copyright: draft.content.footer_copyright.clone(),
        icp_number: draft.content.icp_number.clone(),
        about_md: draft.content.about_md.clone(),
        email: draft.content.email.clone(),
        social_links: draft.content.social_links.clone(),
        home: draft.content.home,
        has_unpublished_changes: has_changes,
    };

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// `PUT /api/admin/site-config`
///
/// 需管理员。整表覆盖保存草稿。
pub async fn save_draft(
    State(state): State<AppState>,
    body: Result<axum::Json<SaveDraftRequest>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, AppError> {
    let Json(req) = body.map_err(|e| {
        tracing::debug!(error = %e, "站点配置请求体解析失败");
        AppError::business(ErrorCode::ParamMissing)
    })?;

    let content = SiteConfigContent {
        site_name: req.site_name,
        logo_url: req.logo_url,
        avatar_url: req.avatar_url,
        logo_node_id: req.logo_node_id,
        avatar_node_id: req.avatar_node_id,
        slogan: req.slogan,
        seo_description: req.seo_description,
        footer_copyright: req.footer_copyright,
        icp_number: req.icp_number,
        about_md: req.about_md,
        email: req.email,
        social_links: req.social_links,
        home: req.home.into(),
    };

    let saved = state.site_config_service().save_draft(&content).await?;

    let has_changes = match state.site_config_service().published().await {
        Ok(published) => {
            config_service::has_unpublished_changes(&saved.content, &published.content)
        }
        Err(_) => true,
    };

    let data = SaveDraftResponse {
        version: saved.version,
        status: "draft",
        saved_at: saved.updated_at,
        has_unpublished_changes: has_changes,
    };

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// `POST /api/admin/site-config/publish`
///
/// 需管理员。发布草稿。
pub async fn publish(State(state): State<AppState>) -> Result<Response, AppError> {
    let published = state.site_config_service().publish().await?;

    let data = PublishResponse {
        version: published.version,
        status: "published",
        published_at: published.published_at,
        updated_at: published.updated_at,
    };

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// `POST /api/admin/site-config/reset`
///
/// 需管理员。放弃草稿。
pub async fn reset_draft(State(state): State<AppState>) -> Result<Response, AppError> {
    let draft = state.site_config_service().reset_draft().await?;

    let data = ResetDraftResponse {
        version: draft.version,
        status: "draft",
        source: "published",
        reset_at: chrono::Utc::now(),
    };

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// 让编译器知道 `SocialLinkKind` 被使用（序列化需要）。
#[allow(dead_code)]
fn _kind_marker() -> SocialLinkKind {
    SocialLinkKind::Custom
}
