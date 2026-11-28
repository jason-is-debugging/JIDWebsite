//! 访客侧网盘接口。
//!
//! 契约主文档 §四：目录树、目录内容列表、文件下载、文件内联预览。
//!
//! **权限校验不在这里**，全在 service 层。
//! 不可见资源一律 404（`30002`），不返回 403。

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use tokio_util::io::ReaderStream;

use crate::error::AppError;
use crate::models::drive::DriveNodeKind;
use crate::response::ApiResponse;
use crate::services::drive::{self, DriveNodeBrief};
use crate::state::AppState;

/// 树接口的查询参数。
#[derive(Debug, Deserialize)]
pub struct TreeQuery {
    /// 要展开的节点 ID。省略 = 根节点。
    #[serde(default)]
    pub parent_id: Option<i64>,
}

/// 树接口的响应。
#[derive(Debug, Serialize)]
pub struct TreeResponse {
    pub node: TreeNodePayload,
    pub items: Vec<TreeItemPayload>,
}

/// 树节点本体。
#[derive(Debug, Serialize)]
pub struct TreeNodePayload {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub kind: DriveNodeKind,
    /// 这个节点**实际**有没有子节点（不考虑权限）。
    ///
    /// ⚠️ **真实存在性，不是访客可见性** —— 目录里全是私有子节点时它是 `true`。
    /// 前端靠它区分「这个目录是空的」与「这个目录没有公开内容」。
    /// 契约 §4.1 / §4.2。
    pub has_children: bool,
}

/// 树里的一个子项。
#[derive(Debug, Serialize)]
pub struct TreeItemPayload {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub kind: DriveNodeKind,
    /// 这一项自己有没有子节点。
    pub has_children: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// 内容列表的响应。
#[derive(Debug, Serialize)]
pub struct ChildrenResponse {
    pub node: TreeNodePayload,
    pub items: Vec<DriveNodeBriefPayload>,
}

/// 访客侧节点摘要。
///
/// **不含 `permission` 字段** —— 下发了等于泄露"这个节点本来是私有的"。
#[derive(Debug, Serialize)]
pub struct DriveNodeBriefPayload {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub name: String,
    pub kind: DriveNodeKind,
    pub size: i64,
    pub mime: Option<String>,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// 访客侧节点详情响应。
///
/// **不含权限字段** —— 祖先链是路径信息，不泄露权限状态。
#[derive(Debug, Serialize)]
pub struct DetailResponse {
    pub node: DriveNodeBriefPayload,
    pub ancestors: Vec<AncestorPayload>,
    pub download_url: Option<String>,
    pub content_url: Option<String>,
}

/// 祖先链里的一环。
#[derive(Debug, Serialize)]
pub struct AncestorPayload {
    pub id: i64,
    pub name: String,
    pub path: String,
}

/// `GET /api/drive/tree`
///
/// 公开。访客目录树（懒加载，单层）。
///
/// **剪枝在 SQL 层完成** —— 私有节点根本不进结果集。
pub async fn tree(
    State(state): State<AppState>,
    Query(query): Query<TreeQuery>,
) -> Result<Response, AppError> {
    let parent_id = resolve_parent_id(query.parent_id);

    let tree = state.drive_service().guest_tree(parent_id).await?;

    let data = TreeResponse {
        node: tree_node_payload(&tree.node),
        items: tree
            .items
            .iter()
            .map(|i| TreeItemPayload {
                id: i.id,
                parent_id: i.parent_id,
                name: i.name.clone(),
                kind: i.kind,
                has_children: i.has_children,
                created_at: i.created_at,
                updated_at: i.updated_at,
            })
            .collect(),
    };

    Ok(with_no_store(ApiResponse::ok(data).into_response()))
}

/// `GET /api/drive/nodes/{id}/children`
///
/// 公开。目录内容列表。
pub async fn children(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let children = state.drive_service().guest_children(id).await?;

    let data = ChildrenResponse {
        node: tree_node_payload(&children.node),
        items: children.items.iter().map(brief_payload).collect(),
    };

    Ok(with_no_store(ApiResponse::ok(data).into_response()))
}

/// `GET /api/drive/nodes/{id}`
///
/// 公开。访客节点详情：节点自身 + 祖先链 + 下载 / 预览地址。
///
/// **不含权限字段** —— 但**含 `ancestors`**（路径信息，不泄露权限）。
///
/// 存在的理由：访客的树是懒加载的，深链进来时前端手里没有根到当前节点的
/// 完整链，面包屑会断。这个接口把祖先链补齐。
pub async fn detail(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let detail = state.drive_service().guest_detail(id).await?;

    let data = DetailResponse {
        node: brief_payload(&detail.node),
        ancestors: detail
            .ancestors
            .iter()
            .map(|a| AncestorPayload {
                id: a.id,
                name: a.name.clone(),
                path: a.path.clone(),
            })
            .collect(),
        download_url: detail.download_url,
        content_url: detail.content_url,
    };

    Ok(with_no_store(ApiResponse::ok(data).into_response()))
}

/// `GET /api/drive/files/{id}/download`
///
/// 公开。文件下载（流式）。`Content-Disposition: attachment`。
pub async fn download(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let file = state.drive_service().guest_open_file(id).await?;
    Ok(file_response(file, "attachment").await)
}

/// `GET /api/drive/files/{id}/content`
///
/// 公开。文件内联预览（流式）。`Content-Disposition: inline`。
///
/// 与 `/download` **共用同一段 service 逻辑** —— 只有 `Content-Disposition` 不同。
pub async fn content(
    State(state): State<AppState>,
    Path(id): Path<i64>,
) -> Result<Response, AppError> {
    let file = state.drive_service().guest_open_file(id).await?;
    Ok(file_response(file, "inline").await)
}

/// 解析 `parent_id`。省略或非法都用根节点。
///
/// 根节点 ID 固定为 1（迁移里插入的就是 `id=1`）。
fn resolve_parent_id(parent_id: Option<i64>) -> i64 {
    match parent_id {
        Some(id) if id >= 1 => id,
        _ => 1,
    }
}

/// 树节点 → 响应体。
fn tree_node_payload(node: &drive::DriveTreeNode) -> TreeNodePayload {
    TreeNodePayload {
        id: node.id,
        parent_id: node.parent_id,
        name: node.name.clone(),
        kind: node.kind,
        has_children: node.has_children,
    }
}

/// 摘要 → 响应体。
fn brief_payload(node: &DriveNodeBrief) -> DriveNodeBriefPayload {
    DriveNodeBriefPayload {
        id: node.id,
        parent_id: node.parent_id,
        name: node.name.clone(),
        kind: node.kind,
        size: node.size,
        mime: node.mime.clone(),
        created_at: node.created_at,
        updated_at: node.updated_at,
    }
}

/// 组装文件流响应。
async fn file_response(file: drive::GuestFile, disposition: &str) -> Response {
    let size = file.size;
    let mime = file.mime.clone();
    let name = file.name.clone();

    let stream = ReaderStream::new(file.file);
    let mut response = Body::from_stream(stream).into_response();

    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_str(&mime)
            .unwrap_or(header::HeaderValue::from_static("application/octet-stream")),
    );
    headers.insert(
        header::CONTENT_LENGTH,
        header::HeaderValue::from_str(&size.to_string())
            .unwrap_or(header::HeaderValue::from_static("0")),
    );

    let cd = crate::services::drive_storage::content_disposition(disposition, &name);
    if let Ok(value) = header::HeaderValue::from_str(&cd) {
        headers.insert(header::CONTENT_DISPOSITION, value);
    }

    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("public, max-age=300"),
    );

    response
}

/// 加 `Cache-Control: no-store`。
///
/// 访客树与内容列表**不缓存** —— 需求 §5.1 要求"权限设为私有后访客端立刻看不到"，
/// 任何缓存窗口都与"立刻生效"矛盾。
fn with_no_store(response: Response) -> Response {
    let mut response = response;
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("no-store"),
    );
    response
}
