//! 后台文章接口：列表、详情、创建、更新、删除、批量、流转、置顶、清零。
//!
//! **权限校验在 service 层** —— handler 只解析参数、组装响应。

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;

use crate::error::{AppError, ErrorCode};
use crate::models::blog::{
    AdminArticleSort, ArticleSource, BatchAction, TagMatchMode, Visibility,
};
use crate::response::ApiResponse;
use crate::services::blog::admin_article_types::{BatchParams, CreateArticleParams, UpdateArticleParams};
use crate::state::AppState;

use super::guest::{normalize_paging, parse_tag_mode};

/// 后台列表的查询参数。
#[derive(Debug, Deserialize)]
pub struct AdminArticleListQuery {
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub page_size: Option<i64>,
    /// 草稿开关。默认关 —— 草稿不进结果集。
    #[serde(default)]
    pub include_draft: Option<bool>,
    /// 可见性筛选。`all` / `public` / `private` / `draft`。
    #[serde(default)]
    pub visibility: Option<String>,
    /// 关键词。匹配标题 / 摘要 / 正文。
    #[serde(default)]
    pub keyword: Option<String>,
    #[serde(default)]
    pub category_id: Option<i64>,
    #[serde(default)]
    pub tags: Option<String>,
    #[serde(default)]
    pub tag_mode: Option<String>,
    /// 排序。`updated_at`（默认）/ `published_at` / `view_count`。
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub is_top: Option<bool>,
}

/// 解析可见性筛选。
///
/// **`all` = 不筛可见性**（仍受草稿开关约束）。
pub fn parse_visibility_filter(
    value: Option<&str>,
) -> Result<Option<Visibility>, AppError> {
    match value {
        None => Ok(None),
        Some("all") => Ok(None),
        Some("public") => Ok(Some(Visibility::Public)),
        Some("private") => Ok(Some(Visibility::Private)),
        Some("draft") => Ok(Some(Visibility::Draft)),
        Some(other) => Err(AppError::business_with(
            ErrorCode::ParamInvalid,
            format!("可见性筛选「{other}」不合法。可选值：all / public / private / draft"),
        )),
    }
}

/// 解析后台排序。非法值报 `10002`。
pub fn parse_admin_sort(value: Option<&str>) -> Result<AdminArticleSort, AppError> {
    match value {
        None => Ok(AdminArticleSort::UpdatedAt),
        Some(v) => AdminArticleSort::from_query(v).ok_or_else(|| {
            AppError::business_with(
                ErrorCode::ParamInvalid,
                format!("排序方式「{v}」不合法。可选值：updated_at / published_at / view_count"),
            )
        }),
    }
}

/// `GET /api/admin/blog/articles`
///
/// 后台文章列表。**默认不含草稿**（草稿开关默认关）。
pub async fn list_articles(
    State(state): State<AppState>,
    Query(query): Query<AdminArticleListQuery>,
) -> Result<Response, AppError> {
    let (page, page_size) = normalize_paging(query.page, query.page_size);
    let visibility = parse_visibility_filter(query.visibility.as_deref())?;
    let sort = parse_admin_sort(query.sort.as_deref())?;
    let tag_mode = parse_tag_mode(query.tag_mode.as_deref())?;

    let data = state
        .blog_service()
        .admin_list_articles(crate::repositories::sqlx::AdminArticleListQuery {
            page,
            page_size,
            include_draft: query.include_draft.unwrap_or(false),
            visibility,
            keyword: query.keyword.filter(|k| !k.trim().is_empty()),
            category_id: query.category_id,
            tag_ids: Vec::new(),
            tag_mode,
            sort,
            is_top: query.is_top,
        })
        .await?;

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// `GET /api/admin/blog/articles/{id}`
///
/// 后台文章详情。含封面异常提示。
pub async fn article_detail(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let data = state.blog_service().admin_article_detail(id).await?;
    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// 创建 / 更新文章的请求体。
#[derive(Debug, Deserialize)]
pub struct ArticlePayload {
    pub title: String,
    /// 手填别名。省略 = 自动生成（创建时）/ 保持原样（更新时）。
    #[serde(default)]
    pub slug: Option<String>,
    /// 摘要。省略 = 从正文自动截取（创建时）/ 保持原样（更新时）。
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub content_md: String,
    #[serde(default)]
    pub cover_node_id: Option<i64>,
    /// 外部封面地址（逃生舱）。
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub category_id: Option<i64>,
    /// 可见性。默认 `draft`（新建时不意外公开）。
    #[serde(default)]
    pub visibility: Option<String>,
    #[serde(default)]
    pub is_top: Option<bool>,
    /// 标签 ID 列表。
    #[serde(default)]
    pub tag_ids: Option<Vec<i64>>,
    /// **乐观并发版本号**。更新时必须带上。
    #[serde(default)]
    pub revision: Option<i64>,
}

/// 解析可见性。
pub fn parse_visibility(value: Option<&str>, default: Visibility) -> Result<Visibility, AppError> {
    match value {
        None => Ok(default),
        Some(v) => match v {
            "public" => Ok(Visibility::Public),
            "private" => Ok(Visibility::Private),
            "draft" => Ok(Visibility::Draft),
            other => Err(AppError::business_with(
                ErrorCode::ParamInvalid,
                format!("可见性「{other}」不合法。可选值：public / private / draft"),
            )),
        },
    }
}

/// `POST /api/admin/blog/articles`
///
/// 创建文章。
pub async fn create_article(
    State(state): State<AppState>,
    Json(payload): Json<ArticlePayload>,
) -> Result<Response, AppError> {
    let visibility = parse_visibility(payload.visibility.as_deref(), Visibility::Draft)?;

    let result = state
        .blog_service()
        .create_article(CreateArticleParams {
            title: payload.title,
            slug: payload.slug,
            summary: payload.summary,
            content_md: payload.content_md,
            cover_node_id: payload.cover_node_id,
            cover_url: payload.cover_url,
            category_id: payload.category_id,
            visibility,
            is_top: payload.is_top.unwrap_or(false),
            source: ArticleSource::Editor,
            tag_ids: payload.tag_ids.unwrap_or_default(),
        })
        .await?;

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(serde_json::json!({
            "id": result.id,
            "slug": result.slug,
            "revision": result.revision,
            "warnings": result.warnings,
        })),
    )
        .into_response())
}

/// `PUT /api/admin/blog/articles/{id}`
///
/// 更新文章。**必须带 `revision`** —— 不一致报 `409` + `40005`。
pub async fn update_article(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<ArticlePayload>,
) -> Result<Response, AppError> {
    // 版本号必填 —— 缺了就报错，不当成"不检查并发"。
    let revision = payload.revision.ok_or_else(|| {
        AppError::business_with(
            ErrorCode::ParamMissing,
            "缺少 revision 字段。更新文章必须带上当前版本号",
        )
    })?;

    let visibility = parse_visibility(payload.visibility.as_deref(), Visibility::Draft)?;

    let data = state
        .blog_service()
        .update_article(
            id,
            UpdateArticleParams {
                title: payload.title,
                slug: payload.slug,
                summary: payload.summary,
                content_md: payload.content_md,
                cover_node_id: payload.cover_node_id,
                cover_url: payload.cover_url,
                category_id: payload.category_id,
                visibility,
                is_top: payload.is_top.unwrap_or(false),
                revision,
                tag_ids: payload.tag_ids,
            },
        )
        .await?;

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// `DELETE /api/admin/blog/articles/{id}`
///
/// 删除文章。
pub async fn delete_article(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let data = state.blog_service().delete_article(id).await?;
    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// 批量操作的请求体。
#[derive(Debug, Deserialize)]
pub struct BatchPayload {
    /// 动作。`delete` / `set_visibility` / `set_category` / `set_tags`。
    pub action: String,
    /// 文章 ID 列表。**上限 100 篇**，超限报 `40008`。
    #[serde(default)]
    pub article_ids: Vec<i64>,
    /// `set_visibility` 的目标可见性。
    #[serde(default)]
    pub visibility: Option<String>,
    /// `set_category` 的目标分类。省略 = 置为未分类。
    #[serde(default)]
    pub category_id: Option<i64>,
    /// `set_tags` 的目标标签。
    #[serde(default)]
    pub tag_ids: Option<Vec<i64>>,
}

/// `POST /api/admin/blog/articles/batch`
///
/// 批量操作。
pub async fn batch_articles(
    State(state): State<AppState>,
    Json(payload): Json<BatchPayload>,
) -> Result<Response, AppError> {
    let action = BatchAction::from_query(&payload.action).ok_or_else(|| {
        AppError::business_with(
            ErrorCode::ParamInvalid,
            format!(
                "批量动作「{}」不合法。可选值：delete / set_visibility / set_category / set_tags",
                payload.action
            ),
        )
    })?;

    let visibility = match payload.visibility.as_deref() {
        Some(v) => Some(parse_visibility(Some(v), Visibility::Draft)?),
        None => None,
    };

    let data = state
        .blog_service()
        .batch_articles(BatchParams {
            action,
            article_ids: payload.article_ids,
            visibility,
            category_id: payload.category_id,
            tag_ids: payload.tag_ids,
        })
        .await?;

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// 可见性流转的请求体。
#[derive(Debug, Deserialize)]
pub struct VisibilityPayload {
    /// 目标可见性。
    pub visibility: String,
    /// 乐观并发版本号。带上才检查并发。
    #[serde(default)]
    pub revision: Option<i64>,
}

/// `PUT /api/admin/blog/articles/{id}/visibility`
///
/// 流转可见性。
///
/// ⚠️ **从公开退回草稿 / 私有时保留原发布时间**。
pub async fn change_visibility(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<VisibilityPayload>,
) -> Result<Response, AppError> {
    let visibility = parse_visibility(Some(&payload.visibility), Visibility::Draft)?;

    let data = state
        .blog_service()
        .change_visibility(id, visibility, payload.revision)
        .await?;

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// 置顶的请求体。
#[derive(Debug, Deserialize)]
pub struct TopPayload {
    /// 是否置顶。
    pub is_top: bool,
}

/// `PUT /api/admin/blog/articles/{id}/top`
///
/// 设置 / 取消置顶。
pub async fn set_top(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<TopPayload>,
) -> Result<Response, AppError> {
    let data = state.blog_service().set_top(id, payload.is_top).await?;
    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// `POST /api/admin/blog/articles/{id}/views/reset`
///
/// 单篇阅读量清零。
pub async fn reset_view_count(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let data = state.blog_service().reset_article_view_count(id).await?;
    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// `POST /api/admin/blog/articles/views/reset`
///
/// 全部文章阅读量清零。
pub async fn reset_all_view_counts(State(state): State<AppState>) -> Result<Response, AppError> {
    let data = state.blog_service().reset_all_view_counts().await?;
    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// 标签匹配模式的类型别名（给 handler 用）。
pub type TagMode = TagMatchMode;
