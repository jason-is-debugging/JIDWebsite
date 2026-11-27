//! 站点素材接口。
//!
//! 契约 §3.6.1（上传，需管理员）与 §3.6.2（读取，公开）。
//!
//! 注意 §3.6.2 是全站**唯一**成功响应不是 JSON 包装的接口 ——
//! 成功时直接返回文件流，失败时仍返回统一 JSON 错误体。

use axum::body::Body;
use axum::extract::{Multipart, Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::Datelike;
use serde::Serialize;
use tokio_util::io::ReaderStream;

use crate::error::{AppError, ErrorCode};
use crate::response::ApiResponse;
use crate::services::site_asset;
use crate::services::site_asset_storage;
use crate::state::AppState;

/// 上传响应。契约 §3.6.1 的 `data` 结构。
#[derive(Debug, Serialize)]
pub struct UploadAssetResponse {
    /// 站内相对路径，直接写进 `logo_url` / `avatar_url`。
    pub url: String,
    /// 相对存储根的路径，`/` 分隔。
    pub path: String,
    /// 服务端生成的最终文件名。
    pub filename: String,
    /// 实际探测到的 MIME 类型。
    pub mime: String,
    /// 文件字节数。
    pub size: u64,
    /// 图片像素宽。探测失败为 `null`。
    pub width: Option<u32>,
    /// 图片像素高。探测失败为 `null`。
    pub height: Option<u32>,
}

/// `POST /api/admin/site-assets`
///
/// 需管理员。multipart 字段名固定为 `file`。
///
/// 原始文件名直接丢弃，不看、不存、不回显。
pub async fn upload(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<Response, AppError> {
    let max_bytes = state.config().site_asset_max_size;

    while let Some(item) = multipart.next_field().await.map_err(|e| {
        tracing::debug!(error = %e, "multipart 解析失败");
        AppError::business(ErrorCode::ParamMissing)
    })? {
        if item.name() != Some("file") {
            // 其它字段跳过：不认识的文件直接忽略，不让它占内存。
            continue;
        }

        // 把 multipart 的字段流转成统一的字节流类型。
        // 流的生命周期挂在 `multipart` 上，所以整个落盘过程都在这个作用域里完成。
        let mut chunks: site_asset_storage::UploadChunks<'_> =
            Box::pin(futures::StreamExt::map(item, |res| {
                res.map_err(|e| {
                    tracing::debug!(error = %e, "读取上传内容失败");
                    AppError::business(ErrorCode::InternalError)
                })
            }));

        return save_upload(state, &mut chunks, max_bytes).await;
    }

    // 整个 multipart 里没有 `file` 字段。
    Err(AppError::business_with(
        ErrorCode::ParamMissing,
        "缺少必要参数",
    ))
}

/// 把上传流落盘并组装响应。
async fn save_upload(
    state: AppState,
    chunks: &mut site_asset_storage::UploadChunks<'_>,
    max_bytes: usize,
) -> Result<Response, AppError> {
    // 按日期分目录，避免单目录文件过多。
    let now = chrono::Utc::now();
    let rel_dir = format!("{:04}/{:02}/{}", now.year(), now.month(), now.day());

    let root = state
        .config()
        .storage_dir
        .join(site_asset::SITE_ASSET_SUBDIR);
    let dir = root.join(&rel_dir);

    tokio::fs::create_dir_all(&dir).await.map_err(|e| {
        tracing::error!(error = %e, path = %dir.display(), "创建素材目录失败");
        AppError::business(ErrorCode::InternalError)
    })?;

    // 先落盘到临时名，成功后改成正式名 —— 正式名依赖嗅探出的扩展名。
    //
    // 临时名带随机 id，**每个上传请求各不相同**。
    // 用固定名（早期版本是 `upload.tmp`）时，并发请求会写同一个文件：
    // 后到的把前一个的内容顶掉，前一个 rename 时文件已经不在，
    // 直接 500。实测并发 40 次只有 1 次成功。
    //
    // 守卫负责清理：任何失败路径（校验失败、超限、rename 失败）都会删掉
    // 自己的临时文件，不留孤儿。
    let mut temp = site_asset_storage::TempFileGuard::new(&dir);
    let temp_target = temp.path().to_path_buf();

    let stored = site_asset_storage::store_asset(chunks, &temp_target, max_bytes).await?;

    let filename = format!(
        "{}.{}",
        site_asset::generate_asset_id(),
        stored.mime_to_extension()
    );
    let target = dir.join(&filename);

    if let Err(e) = tokio::fs::rename(&temp_target, &target).await {
        tracing::error!(error = %e, "重命名素材文件失败");
        // 临时文件由守卫在 drop 时清理，这里不用手动删。
        return Err(AppError::business(ErrorCode::InternalError));
    }

    // 已经是正式文件了，守卫不再管它。
    temp.disarm();

    let rel_path = format!("{rel_dir}/{filename}");

    let data = UploadAssetResponse {
        url: format!("/api/site-assets/{rel_path}"),
        path: rel_path,
        filename,
        mime: stored.mime,
        size: stored.size,
        width: stored.width,
        height: stored.height,
    };

    Ok((StatusCode::OK, ApiResponse::ok(data)).into_response())
}

/// `GET /api/site-assets/{path}`
///
/// 公开。返回文件流，不走 JSON 包装。
///
/// 路径安全是硬要求：解码 → 规范化 → 拼根 → 前缀校验。
/// 任一步不过返回 404（不是 403），不泄露文件是否存在。
pub async fn read_asset(
    State(state): State<AppState>,
    Path(path): Path<String>,
) -> Result<Response, AppError> {
    let root = state
        .config()
        .storage_dir
        .join(site_asset::SITE_ASSET_SUBDIR);

    // 1. 规范化路径段（消解 `.`、拒绝 `..`、校验结构）。
    let segments = site_asset::normalize_asset_path(&path)?;

    // 2. 拼到存储根下并做前缀校验。
    let file_path = site_asset::resolve_within_root(&root, &segments)?;

    // 3. 最后一道防线：再确认一次仍在根内。
    if !site_asset::is_within_root(&root, &file_path) {
        return Err(AppError::business_with(
            ErrorCode::ResourceNotVisible,
            "文件不存在",
        ));
    }

    // 4. 打开文件（不存在也是 404）。
    let file = site_asset_storage::open_asset(&file_path).await?;

    // 5. Content-Type 按扩展名映射。
    let mime = site_asset::mime_for_path(&file_path).unwrap_or("application/octet-stream");
    let size = site_asset_storage::file_size(&file_path).await?;

    // 文件流返回，不整个读进内存。
    let stream = ReaderStream::new(file);

    let mut response = Body::from_stream(stream).into_response();

    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_str(mime)
            .unwrap_or(header::HeaderValue::from_static("application/octet-stream")),
    );
    headers.insert(
        header::CONTENT_LENGTH,
        header::HeaderValue::from_str(&size.to_string())
            .unwrap_or(header::HeaderValue::from_static("0")),
    );
    // 文件名含随机 id，内容变了文件名就变，可以长期缓存。
    headers.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("public, max-age=31536000, immutable"),
    );

    Ok(response)
}
