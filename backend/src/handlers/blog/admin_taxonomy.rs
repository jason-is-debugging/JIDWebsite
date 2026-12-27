//! 后台分类与标签接口：列表、创建、更新、删除、影响预检。

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;

use crate::error::{AppError, ErrorCode};
use crate::models::blog::{CategoryDeleteStrategy, TagColor, TagDeleteStrategy};
use crate::response::ApiResponse;
use crate::services::blog::admin_category_types::{CreateCategoryParams, UpdateCategoryParams};
use crate::services::blog::admin_tag::{CreateTagParams, UpdateTagParams};
use crate::state::AppState;

/// `GET /api/admin/blog/categories`
///
/// 后台分类列表（含全部可见性文章数）。
pub async fn list_categories(State(state): State<AppState>) -> Result<Response, AppError> {
    let data = state.blog_service().admin_categories().await?;
    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// 分类的请求体。
#[derive(Debug, Deserialize)]
pub struct CategoryPayload {
    pub name: String,
    /// 手填别名。省略 = 自动生成。
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub sort_order: Option<i32>,
    #[serde(default)]
    pub cover_node_id: Option<i64>,
}

/// `POST /api/admin/blog/categories`
///
/// 创建分类。
pub async fn create_category(
    State(state): State<AppState>,
    Json(payload): Json<CategoryPayload>,
) -> Result<Response, AppError> {
    let result = state
        .blog_service()
        .create_category(CreateCategoryParams {
            name: payload.name,
            slug: payload.slug,
            description: payload.description,
            sort_order: payload.sort_order.unwrap_or(0),
            cover_node_id: payload.cover_node_id,
        })
        .await?;

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(serde_json::json!({
            "id": result.id,
            "slug": result.slug,
        })),
    )
        .into_response())
}

/// `PUT /api/admin/blog/categories/{id}`
///
/// 更新分类。
pub async fn update_category(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<CategoryPayload>,
) -> Result<Response, AppError> {
    let data = state
        .blog_service()
        .update_category(
            id,
            UpdateCategoryParams {
                name: payload.name,
                slug: payload.slug,
                description: payload.description,
                sort_order: payload.sort_order.unwrap_or(0),
                cover_node_id: payload.cover_node_id,
            },
        )
        .await?;

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// 删除分类的查询参数。
#[derive(Debug, Deserialize)]
pub struct DeleteCategoryQuery {
    /// 处理策略。`migrate` / `uncategorize` / `delete_articles`。
    #[serde(default)]
    pub strategy: Option<String>,
    /// `migrate` 策略的目标分类 ID。
    #[serde(default)]
    pub target_category_id: Option<i64>,
}

/// 解析删除策略。非法值报 `40009`。
pub fn parse_category_strategy(value: Option<&str>) -> Result<CategoryDeleteStrategy, AppError> {
    match value {
        None => Ok(CategoryDeleteStrategy::Uncategorized),
        Some(v) => CategoryDeleteStrategy::from_query(v).ok_or_else(|| {
            AppError::business_with(
                ErrorCode::InvalidStrategy,
                format!(
                    "不支持的处理方式「{v}」。可选值：migrate / uncategorize / delete_articles"
                ),
            )
        }),
    }
}

/// `DELETE /api/admin/blog/categories/{id}`
///
/// 删除分类。**策略必须显式执行** —— 不会靠 FK 的 SET NULL 兜底。
pub async fn delete_category(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(query): Query<DeleteCategoryQuery>,
) -> Result<Response, AppError> {
    let strategy = parse_category_strategy(query.strategy.as_deref())?;

    let data = state
        .blog_service()
        .delete_category(id, strategy, query.target_category_id)
        .await?;

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// `GET /api/admin/blog/categories/{id}/delete-preview`
///
/// 删除分类的影响预检。
pub async fn preview_category_delete(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let data = state.blog_service().preview_category_delete(id).await?;
    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// `GET /api/admin/blog/tags`
///
/// 后台标签列表（含 0 篇的标签）。
pub async fn list_tags(State(state): State<AppState>) -> Result<Response, AppError> {
    let data = state.blog_service().admin_tags().await?;
    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// 标签的请求体。
#[derive(Debug, Deserialize)]
pub struct TagPayload {
    pub name: String,
    /// 手填别名。省略 = 自动生成。
    #[serde(default)]
    pub slug: Option<String>,
    /// 预设色名。`default` / `primary` / `success` / `warning` / `danger` / `info`。
    #[serde(default)]
    pub color: Option<String>,
}

/// 解析标签颜色。非法值报 `10002`。
pub fn parse_tag_color(value: Option<&str>) -> Result<TagColor, AppError> {
    match value {
        None => Ok(TagColor::Default),
        Some(v) => match v {
            "default" => Ok(TagColor::Default),
            "primary" => Ok(TagColor::Primary),
            "success" => Ok(TagColor::Success),
            "warning" => Ok(TagColor::Warning),
            "danger" => Ok(TagColor::Danger),
            "info" => Ok(TagColor::Info),
            other => Err(AppError::business_with(
                ErrorCode::ParamInvalid,
                format!(
                    "标签颜色「{other}」不合法。可选值：default / primary / success / warning / danger / info"
                ),
            )),
        },
    }
}

/// `POST /api/admin/blog/tags`
///
/// 创建标签。**同名标签只警告不报错**。
pub async fn create_tag(
    State(state): State<AppState>,
    Json(payload): Json<TagPayload>,
) -> Result<Response, AppError> {
    let color = parse_tag_color(payload.color.as_deref())?;

    let result = state
        .blog_service()
        .create_tag(CreateTagParams {
            name: payload.name,
            slug: payload.slug,
            color,
        })
        .await?;

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(serde_json::json!({
            "id": result.id,
            "slug": result.slug,
            "warnings": result.warnings,
        })),
    )
        .into_response())
}

/// `PUT /api/admin/blog/tags/{id}`
///
/// 更新标签。
pub async fn update_tag(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Json(payload): Json<TagPayload>,
) -> Result<Response, AppError> {
    let color = parse_tag_color(payload.color.as_deref())?;

    let data = state
        .blog_service()
        .update_tag(
            id,
            UpdateTagParams {
                name: payload.name,
                slug: payload.slug,
                color,
            },
        )
        .await?;

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// 删除标签的查询参数。
#[derive(Debug, Deserialize)]
pub struct DeleteTagQuery {
    /// 处理策略。`unbind`（默认）/ `delete_articles`。
    #[serde(default)]
    pub strategy: Option<String>,
}

/// 解析标签删除策略。非法值报 `40009`。
pub fn parse_tag_strategy(value: Option<&str>) -> Result<TagDeleteStrategy, AppError> {
    match value {
        None => Ok(TagDeleteStrategy::Unbind),
        Some(v) => TagDeleteStrategy::from_query(v).ok_or_else(|| {
            AppError::business_with(
                ErrorCode::InvalidStrategy,
                format!("不支持的处理方式「{v}」。可选值：unbind / delete_articles"),
            )
        }),
    }
}

/// `DELETE /api/admin/blog/tags/{id}`
///
/// 删除标签。**默认只解绑**，文章本身不受影响。
pub async fn delete_tag(
    State(state): State<AppState>,
    Path(id): Path<i64>,
    Query(query): Query<DeleteTagQuery>,
) -> Result<Response, AppError> {
    let strategy = parse_tag_strategy(query.strategy.as_deref())?;

    let data = state.blog_service().delete_tag(id, strategy).await?;
    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// `GET /api/admin/blog/tags/{id}/delete-preview`
///
/// 删除标签的影响预检。
pub async fn preview_tag_delete(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let data = state.blog_service().preview_tag_delete(id).await?;
    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}
