//! 站点素材的落盘与读取。
//!
//! 契约 §3.6 的文件 IO 部分：
//!
//! - **流式落盘**：文件边收边写，绝不整个读入内存。
//! - **超限立即中断**并删除已写入的半截文件。
//! - **读取也走流**，不把文件读进内存。

use std::path::Path;

use futures::StreamExt;
use tokio::io::AsyncWriteExt;

use crate::error::{AppError, ErrorCode};
use crate::services::site_asset;

/// 上传内容的字节流。出错时用 `AppError` 包装。
///
/// 生命周期与具体的 multipart 实现绑定 —— 用 `Box` + `'static` 会逼着
/// 把整个文件读进内存，违背"流式落盘"的要求。
pub type UploadChunks<'a> = std::pin::Pin<
    Box<dyn futures::Stream<Item = Result<axum::body::Bytes, AppError>> + Send + 'a>,
>;

/// 落盘一个素材文件。
///
/// `chunks` 是上传内容的字节流。写入过程中：
/// - 超过 `max_bytes` 立即中断，删除半截文件，返回 `10005`。
/// - 磁盘写入失败同样清理半截文件，返回 `60003`。
///
/// 返回落盘后的元数据。
pub async fn store_asset(
    chunks: &mut UploadChunks<'_>,
    target: &Path,
    max_bytes: usize,
) -> Result<site_asset::StoredAsset, AppError> {
    // 扩展名由服务端嗅探文件头决定 —— 先读一小段头部。
    // 头部本身也会写回文件，不丢内容。
    let mut header: Vec<u8> = Vec::with_capacity(HEADER_LEN);

    while header.len() < HEADER_LEN {
        let Some(item) = chunks.next().await else {
            break;
        };

        let chunk = item?;
        header.extend_from_slice(&chunk);
    }

    let Some(image_type) = site_asset::sniff_image_type(&header) else {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "文件不是有效的图片",
        ));
    };

    let mut file = tokio::fs::File::create(target).await.map_err(|e| {
        tracing::error!(error = %e, path = %target.display(), "创建素材文件失败");
        AppError::business(ErrorCode::InternalError)
    })?;

    let mut written = header.len() as u64;

    // 头部本身就超限的情况。
    if written > max_bytes as u64 {
        cleanup(target);
        return Err(AppError::business_with(
            ErrorCode::PayloadTooLarge,
            "图片大小不能超过 5 MB",
        ));
    }

    if let Err(e) = file.write_all(&header).await {
        cleanup(target);
        tracing::error!(error = %e, "写入素材文件失败");
        return Err(AppError::business(ErrorCode::InternalError));
    }

    // 边收边写，超过上限就中断。
    while let Some(item) = chunks.next().await {
        let chunk = item?;

        written += chunk.len() as u64;

        if written > max_bytes as u64 {
            cleanup(target);
            return Err(AppError::business_with(
                ErrorCode::PayloadTooLarge,
                "图片大小不能超过 5 MB",
            ));
        }

        if let Err(e) = file.write_all(&chunk).await {
            cleanup(target);
            tracing::error!(error = %e, "写入素材文件失败");
            return Err(AppError::business(ErrorCode::InternalError));
        }
    }

    if let Err(e) = file.flush().await {
        cleanup(target);
        tracing::error!(error = %e, "刷新素材文件失败");
        return Err(AppError::business(ErrorCode::InternalError));
    }
    drop(file);

    Ok(site_asset::StoredAsset {
        url: String::new(),
        path: String::new(),
        filename: String::new(),
        mime: image_type.mime.to_string(),
        size: written,
        width: None,
        height: None,
    })
}

/// 文件头字节数。够覆盖 PNG / GIF / WebP / JPEG 的魔数。
const HEADER_LEN: usize = 32;

/// 读文件的元信息（字节数）。
pub async fn file_size(path: &Path) -> Result<u64, AppError> {
    let meta = tokio::fs::metadata(path)
        .await
        .map_err(|_| AppError::business_with(ErrorCode::ResourceNotVisible, "文件不存在"))?;
    Ok(meta.len())
}

/// 删除半截文件。失败只记日志 —— 主错误已经要返回了。
pub fn cleanup(path: &Path) {
    if let Err(e) = std::fs::remove_file(path) {
        if e.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!(error = %e, path = %path.display(), "清理半截素材文件失败");
        }
    }
}

/// 打开素材文件用于流式返回。
pub async fn open_asset(path: &Path) -> Result<tokio::fs::File, AppError> {
    tokio::fs::File::open(path)
        .await
        .map_err(|_| AppError::business_with(ErrorCode::ResourceNotVisible, "文件不存在"))
}
