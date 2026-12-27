//! 访客侧博客接口：列表、详情、分类、标签、检索、相邻文章。
//!
//! **权限判定在 service 层** —— handler 只做参数解析与响应组装。
//! 私有 / 草稿文章对访客一律 404（不泄露存在性）。

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use super::peer_ip::PeerIp;
use crate::error::{AppError, ErrorCode};
use crate::middleware::auth::extract_token_from_headers;
use crate::models::blog::{ArticleSort, TagMatchMode};
use crate::response::ApiResponse;
use crate::services::blog::guest::{GuestListParams, GuestSearchParams};
use crate::services::blog::view_count::ViewRequest;
use crate::state::AppState;

/// 默认每页条数。
pub const DEFAULT_PAGE_SIZE: i64 = 10;
/// 最大每页条数。
pub const MAX_PAGE_SIZE: i64 = 50;

/// 文章列表的查询参数。
#[derive(Debug, Deserialize)]
pub struct ArticleListQuery {
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub page_size: Option<i64>,
    /// 分类别名（slug）。
    #[serde(default)]
    pub category: Option<String>,
    /// 标签别名。**多个用逗号分隔**。
    #[serde(default)]
    pub tags: Option<String>,
    /// 标签组合模式。`and`（默认）/ `or`。
    #[serde(default)]
    pub tag_mode: Option<String>,
    /// 排序。`latest`（默认）/ `oldest` / `hot`。
    #[serde(default)]
    pub sort: Option<String>,
}

/// 分页参数归一化。
pub fn normalize_paging(page: Option<i64>, page_size: Option<i64>) -> (i64, i64) {
    let page = page.unwrap_or(1).max(1);
    let page_size = page_size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);
    (page, page_size)
}

/// 解析排序。非法值报 `10002`。
pub fn parse_sort(value: Option<&str>) -> Result<ArticleSort, AppError> {
    match value {
        None => Ok(ArticleSort::Latest),
        Some(v) => ArticleSort::from_query(v).ok_or_else(|| {
            AppError::business_with(
                ErrorCode::ParamInvalid,
                format!("排序方式「{v}」不合法。可选值：latest / oldest / hot"),
            )
        }),
    }
}

/// 解析标签组合模式。非法值报 `10002`。
pub fn parse_tag_mode(value: Option<&str>) -> Result<TagMatchMode, AppError> {
    match value {
        None => Ok(TagMatchMode::And),
        Some(v) => TagMatchMode::from_query(v).ok_or_else(|| {
            AppError::business_with(
                ErrorCode::ParamInvalid,
                format!("标签组合模式「{v}」不合法。可选值：and / or"),
            )
        }),
    }
}

/// 解析标签别名列表。逗号分隔，去空白，去重。
pub fn parse_tag_slugs(value: Option<&str>) -> Vec<String> {
    let Some(raw) = value else {
        return Vec::new();
    };

    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for part in raw.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        if seen.insert(trimmed.to_string()) {
            out.push(trimmed.to_string());
        }
    }
    out
}

/// `GET /api/blog/articles`
///
/// 访客侧文章列表。分页 / 分类 / 标签 / 排序。**置顶优先**。
pub async fn list_articles(
    State(state): State<AppState>,
    Query(query): Query<ArticleListQuery>,
) -> Result<Response, AppError> {
    let (page, page_size) = normalize_paging(query.page, query.page_size);
    let sort = parse_sort(query.sort.as_deref())?;
    let tag_mode = parse_tag_mode(query.tag_mode.as_deref())?;

    let data = state
        .blog_service()
        .guest_list_articles(GuestListParams {
            page,
            page_size,
            category_slug: query.category.filter(|c| !c.trim().is_empty()),
            tag_slugs: parse_tag_slugs(query.tags.as_deref()),
            tag_mode,
            sort,
        })
        .await?;

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// `GET /api/blog/articles/{id_or_slug}`
///
/// 访客侧文章详情。**私有 / 草稿 / 不存在一律 404**。
///
/// **触发阅读量计数**（异步，不阻塞响应）。
///
/// `category` query 参数：给了就只在该分类内找相邻文章
/// （从分类筛选页进详情页的场景）。不给则按文章自身的分类找。
pub async fn article_detail(
    State(state): State<AppState>,
    Path(id_or_slug): Path<String>,
    Query(query): Query<ArticleDetailQuery>,
    headers: HeaderMap,
    peer: PeerIp,
) -> Result<Response, AppError> {
    let data = state
        .blog_service()
        .guest_article_detail(&id_or_slug, query.category.as_deref())
        .await?;

    // 触发计数。**异步执行，失败只记日志**（契约 §1.6）。
    //
    // 管理员访问不计数 —— 管理员看自己的文章不该把阅读量刷上去。
    let is_admin = request_is_admin(&state, &headers).await;

    let service = state.blog_service_arc();
    service.spawn_view_count(
        data.id,
        ViewRequest {
            headers,
            peer_ip: peer.0.clone(),
            is_admin,
        },
    );

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// 判断当前请求是不是管理员。
///
/// **查会话而不是查角色** —— 拿不到 token 就不是管理员。
/// 查不到时返回 `false`（当访客处理），不报错 ——
/// 计数逻辑不该影响详情页返回。
async fn request_is_admin(state: &AppState, headers: &HeaderMap) -> bool {
    let Some(token) = extract_token_from_headers(headers) else {
        return false;
    };

    state.auth_service().authenticate(&token).await.is_ok()
}

/// `GET /api/blog/categories`
///
/// 分类列表（含公开文章数）。**0 篇的分类也返回**。
pub async fn list_categories(State(state): State<AppState>) -> Result<Response, AppError> {
    let data = state.blog_service().guest_categories().await?;
    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// `GET /api/blog/tags`
///
/// 标签云（含公开文章数）。**0 篇的标签不返回**。
pub async fn tag_cloud(State(state): State<AppState>) -> Result<Response, AppError> {
    let data = state.blog_service().guest_tag_cloud().await?;
    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// 检索的查询参数。
#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    /// 关键词。空 = 不筛。
    #[serde(default)]
    pub keyword: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub page: Option<i64>,
    #[serde(default)]
    pub page_size: Option<i64>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub tags: Option<String>,
    #[serde(default)]
    pub tag_mode: Option<String>,
    #[serde(default)]
    pub sort: Option<String>,
}

/// `GET /api/blog/search`
///
/// 检索。**按 FTS5 可用性自动切模式**，响应带 `search_mode`。
pub async fn search(
    State(state): State<AppState>,
    Query(query): Query<SearchQuery>,
) -> Result<Response, AppError> {
    let (page, page_size) = normalize_paging(query.page, query.page_size);
    let sort = parse_sort(query.sort.as_deref())?;
    let tag_mode = parse_tag_mode(query.tag_mode.as_deref())?;

    // `keyword` 与 `q` 都接受 —— 前端用哪个都行。
    let keyword = query
        .keyword
        .or(query.q)
        .unwrap_or_default()
        .trim()
        .to_string();

    let data = state
        .blog_service()
        .guest_search(GuestSearchParams {
            keyword,
            page,
            page_size,
            category_slug: query.category.filter(|c| !c.trim().is_empty()),
            tag_slugs: parse_tag_slugs(query.tags.as_deref()),
            tag_mode,
            sort,
        })
        .await?;

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// 相邻文章的查询参数。
#[derive(Debug, Deserialize)]
pub struct NeighborQuery {
    /// 限定在某个分类内找相邻文章。
    #[serde(default)]
    pub category: Option<String>,
}

/// 文章详情的查询参数。
#[derive(Debug, Deserialize)]
pub struct ArticleDetailQuery {
    /// 限定在某个分类内找相邻文章。
    ///
    /// 与 `NeighborQuery` 分开是因为**字段将来可能分化** ——
    /// 详情接口以后可能加别的参数，而 `/neighbors` 不会。
    #[serde(default)]
    pub category: Option<String>,
}

/// `GET /api/blog/articles/{id_or_slug}/neighbors`
///
/// 上一篇 / 下一篇。
pub async fn neighbor_articles(
    State(state): State<AppState>,
    Path(id_or_slug): Path<String>,
    Query(query): Query<NeighborQuery>,
) -> Result<Response, AppError> {
    let data = state
        .blog_service()
        .guest_neighbor_articles(&id_or_slug, query.category.filter(|c| !c.trim().is_empty()))
        .await?;

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}
