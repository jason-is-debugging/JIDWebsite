//! 本地 Markdown 推送接口（P 系列）。

use axum::extract::{Multipart, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, ErrorCode};
use crate::models::blog::Visibility;
use crate::response::ApiResponse;
use crate::services::markdown_push::types::{
    ConflictStrategy, ParsedMarkdownPreview, PublishMarkdownParams, SlugConflictInfo,
    TaxonomyMissingStrategy,
};
use crate::state::AppState;

/// 解析确认页的响应体。
#[derive(Debug, Serialize)]
pub struct PreviewResponse {
    pub filename: String,
    pub title: String,
    pub slug: Option<String>,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub category: Option<String>,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub tags: Vec<String>,
    pub tag_ids: Vec<i64>,
    pub tag_names: Vec<String>,
    pub visibility: Visibility,
    pub summary: String,
    pub cover: Option<String>,
    pub cover_node_id: Option<i64>,
    pub content_md: String,
    pub original_md: String,
    pub conflict: Option<SlugConflictInfo>,
}

/// 入库请求体。
#[derive(Debug, Deserialize)]
pub struct PublishRequest {
    pub filename: String,
    pub title: String,
    pub slug: Option<String>,
    pub published_at: Option<chrono::DateTime<chrono::Utc>>,
    pub category_id: Option<i64>,
    pub category_name: Option<String>,
    pub tag_ids: Option<Vec<i64>>,
    pub tag_names: Option<Vec<String>>,
    pub visibility: Option<Visibility>,
    pub summary: Option<String>,
    pub cover_node_id: Option<i64>,
    pub cover_url: Option<String>,
    pub content_md: String,
    pub original_md: Option<String>,
    /// 同 slug 冲突策略：`overwrite` / `create_new` / `error`，**必填，不默认覆盖**。
    pub conflict_strategy: String,
    /// 分类 / 标签匹配不到时：`create`（默认）/ `skip`。
    #[serde(default)]
    pub taxonomy_missing: Option<String>,
}

/// 入库响应体。
#[derive(Debug, Serialize)]
pub struct PublishResponse {
    pub article_id: i64,
    pub slug: String,
    pub overwritten: bool,
    pub warnings: Vec<String>,
}

/// `POST /api/admin/blog/articles/parse-markdown`
///
/// 需管理员。上传 `.md` 文件，解析元信息并返回确认页数据 + slug 冲突信息。
pub async fn parse_markdown(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    while let Some(field) = multipart.next_field().await.map_err(|e| {
        tracing::debug!(error = %e, "multipart 解析失败");
        AppError::business(ErrorCode::ParamMissing)
    })? {
        if field.name() != Some("file") {
            continue;
        }

        let filename = field.file_name().unwrap_or_default().to_string();
        if !filename.to_ascii_lowercase().ends_with(".md") {
            return Err(AppError::business_with(
                ErrorCode::ValidationFailed,
                "只支持上传 .md 文件",
            ));
        }

        let bytes = field.bytes().await.map_err(|e| {
            tracing::debug!(error = %e, "读取上传文件失败");
            AppError::business(ErrorCode::ParamMissing)
        })?;
        let raw = std::str::from_utf8(&bytes).map_err(|_| {
            AppError::business_with(ErrorCode::ValidationFailed, "文件不是有效的 UTF-8 文本")
        })?;

        let preview = state
            .blog_service()
            .preview_markdown_upload(&filename, raw)
            .await?;
        return Ok((StatusCode::OK, ApiResponse::ok(preview_payload(&preview))).into_response());
    }

    Err(AppError::business_with(
        ErrorCode::ParamMissing,
        "缺少必要参数 file",
    ))
}

/// `POST /api/admin/blog/articles/import-markdown`
///
/// 需管理员。按管理员确认后的字段与冲突策略入库。
pub async fn import_markdown(
    State(state): State<AppState>,
    body: Result<Json<PublishRequest>, axum::extract::rejection::JsonRejection>,
) -> Result<Response, AppError> {
    let Json(req) = body.map_err(|e| {
        tracing::debug!(error = %e, "导入请求体解析失败");
        AppError::business(ErrorCode::ParamMissing)
    })?;

    let conflict_strategy = ConflictStrategy::parse(&req.conflict_strategy).ok_or_else(|| {
        AppError::business_with(
            ErrorCode::InvalidStrategy,
            "冲突处理方式不合法，应为 overwrite / create_new / error",
        )
    })?;
    let taxonomy_missing = match req.taxonomy_missing.as_deref() {
        Some(v) => TaxonomyMissingStrategy::parse(v).ok_or_else(|| {
            AppError::business_with(
                ErrorCode::InvalidStrategy,
                "分类标签匹配策略不合法，应为 create / skip",
            )
        })?,
        None => TaxonomyMissingStrategy::Create,
    };

    let params = PublishMarkdownParams {
        filename: req.filename,
        title: req.title,
        slug: req.slug,
        published_at: req.published_at,
        category_id: req.category_id,
        category_name: req.category_name,
        tag_ids: req.tag_ids.unwrap_or_default(),
        tag_names: req.tag_names.unwrap_or_default(),
        visibility: req.visibility.unwrap_or(Visibility::Draft),
        summary: req.summary.unwrap_or_default(),
        cover_node_id: req.cover_node_id,
        cover_url: req.cover_url,
        content_md: req.content_md,
        original_md: req.original_md.unwrap_or_default(),
        conflict_strategy,
        taxonomy_missing,
    };

    let result = state.blog_service().publish_markdown_upload(params).await?;

    Ok((
        StatusCode::OK,
        ApiResponse::ok(PublishResponse {
            article_id: result.article_id,
            slug: result.slug,
            overwritten: result.overwritten,
            warnings: result.warnings,
        }),
    )
        .into_response())
}

fn preview_payload(preview: &ParsedMarkdownPreview) -> PreviewResponse {
    PreviewResponse {
        filename: preview.filename.clone(),
        title: preview.title.clone(),
        slug: preview.slug.clone(),
        published_at: preview.published_at,
        category: preview.category.clone(),
        category_id: preview.category_id,
        category_name: preview.category_name.clone(),
        tags: preview.tags.clone(),
        tag_ids: preview.tag_ids.clone(),
        tag_names: preview.tag_names.clone(),
        visibility: preview.visibility,
        summary: preview.summary.clone(),
        cover: preview.cover.clone(),
        cover_node_id: preview.cover_node_id,
        content_md: preview.content_md.clone(),
        original_md: preview.original_md.clone(),
        conflict: preview.conflict.clone(),
    }
}
