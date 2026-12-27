//! 网盘交互补齐（阶段四 N 系列）的业务逻辑。
//!
//! 覆盖：文件搜索（N-01）、Markdown 在线编辑（N-07/N-08）、
//! 一键建媒体目录（N-11）、下载计数（N-13）、Range 流式读取（N-03~N-06）。
//!
//! **权限校验集中在这里**：游客搜索走 SQL 层剪枝，后台编辑只由管理员路由触达。

use std::collections::HashMap;
use std::io::SeekFrom;

use axum::body::Body;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::io::ReaderStream;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::drive::{DriveNodeId, DriveNodeKind, DrivePermission};
use crate::repositories::sqlx::{SearchHit, SearchRole};
use crate::services::drive::{types::*, DriveService};
use crate::services::{drive_name, drive_storage};

/// 搜索结果条目（带完整路径与下载计数）。
#[derive(Debug, Clone)]
pub struct FileSearchResult {
    pub id: DriveNodeId,
    pub name: String,
    pub kind: DriveNodeKind,
    pub size: i64,
    pub mime: Option<String>,
    pub full_path: String,
    pub parent_id: Option<DriveNodeId>,
    pub download_count: i64,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// 搜索用户角色。
pub use crate::repositories::sqlx::SearchRole as Role;

/// Markdown 在线编辑读取结果。
#[derive(Debug, Clone)]
pub struct MarkdownDocument {
    pub id: DriveNodeId,
    pub name: String,
    pub path: String,
    pub content: String,
    pub size: i64,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// 一键建媒体目录的结果。
#[derive(Debug, Clone)]
pub struct MediaDirsResult {
    pub created: Vec<DriveNodeDetail>,
    pub existing: Vec<String>,
}

/// 媒体目录清单（N-11）。
pub const MEDIA_DIRS: &[&str] = &["media", "media/images", "media/videos", "media/attachments"];

impl DriveService {
    /// 文件搜索。游客只查可见节点，管理员全域（N-01 / N-02）。
    pub async fn search_files(
        &self,
        keyword: &str,
        role: SearchRole,
        limit: i64,
    ) -> AppResult<Vec<FileSearchResult>> {
        let hits = self.repo().search_by_name(keyword, role, limit).await?;
        let ids: Vec<i64> = hits.iter().map(|h| h.node.id).collect();
        let counts = self.repo().download_counts(&ids).await?;
        Ok(hits.iter().map(|h| to_search_result(h, &counts)).collect())
    }

    /// 读取 Markdown 文件的源码（后台编辑用，N-07）。
    pub async fn read_markdown(&self, id: DriveNodeId) -> AppResult<MarkdownDocument> {
        let node = self.require_node(id).await?;
        if node.kind != DriveNodeKind::File {
            return Err(AppError::business_with(
                ErrorCode::NodeTypeNotAllowed,
                "只能编辑 Markdown 文件",
            ));
        }
        if !is_markdown_name(&node.name) {
            return Err(AppError::business_with(
                ErrorCode::NodeTypeNotAllowed,
                "只能编辑 .md 文件",
            ));
        }

        let abs = drive_storage::absolute_path(self.storage_dir(), &node.path)?;
        let bytes = tokio::fs::read(&abs).await.map_err(|e| {
            tracing::warn!(error = %e, path = %abs.display(), "读取 Markdown 文件失败");
            AppError::business_with(ErrorCode::ResourceNotVisible, "文件不存在")
        })?;
        let content = String::from_utf8(bytes).map_err(|_| {
            AppError::business_with(ErrorCode::ValidationFailed, "文件不是有效的 UTF-8 文本")
        })?;

        let timestamps = self.repo().node_timestamps(id).await?;
        let updated_at = timestamps
            .and_then(|(_, updated)| chrono::DateTime::parse_from_rfc3339(&updated).ok())
            .map(|dt| dt.with_timezone(&chrono::Utc))
            .unwrap_or(node.updated_at);

        Ok(MarkdownDocument {
            id: node.id,
            name: node.name.clone(),
            path: node.path.clone(),
            size: content.len() as i64,
            content,
            updated_at,
        })
    }

    /// 原子保存 Markdown 文件内容（N-07 / N-08）。
    ///
    /// 先写同目录临时文件再 `rename` 覆盖原文件 —— 中途失败不会写坏原文件。
    /// 数据库更新在磁盘成功之后；库失败时尝试用原内容回滚磁盘。
    pub async fn save_markdown(
        &self,
        id: DriveNodeId,
        content: &str,
    ) -> AppResult<DriveNodeDetail> {
        let node = self.require_node(id).await?;
        if node.kind != DriveNodeKind::File || !is_markdown_name(&node.name) {
            return Err(AppError::business_with(
                ErrorCode::NodeTypeNotAllowed,
                "只能编辑 .md 文件",
            ));
        }
        if content.len() as u64 > self.max_upload_bytes() as u64 {
            return Err(AppError::business(ErrorCode::PayloadTooLarge));
        }

        let abs = drive_storage::absolute_path(self.storage_dir(), &node.path)?;
        let parent = abs
            .parent()
            .ok_or_else(|| AppError::business_with(ErrorCode::PathOutOfRoot, "文件路径不合法"))?;

        // 先读原内容用于补偿回滚 —— 只在保存失败时使用。
        let original = tokio::fs::read(&abs)
            .await
            .map_err(|_| AppError::business_with(ErrorCode::ResourceNotVisible, "文件不存在"))?;

        let temp = parent.join(format!(".{}.tmp-{}", node.name, uuid::Uuid::new_v4()));
        if let Err(e) = tokio::fs::write(&temp, content.as_bytes()).await {
            let _ = tokio::fs::remove_file(&temp).await;
            tracing::error!(error = %e, path = %temp.display(), "写入临时 Markdown 文件失败");
            return Err(AppError::business(ErrorCode::InternalError));
        }

        if let Err(e) = tokio::fs::rename(&temp, &abs).await {
            let _ = tokio::fs::remove_file(&temp).await;
            tracing::error!(error = %e, path = %abs.display(), "替换 Markdown 文件失败");
            return Err(AppError::business(ErrorCode::InternalError));
        }

        let now = crate::db::time::format_timestamp(chrono::Utc::now());
        if let Err(e) = self
            .repo()
            .update_file_content(id, content.len() as i64, &now)
            .await
        {
            // 库写失败：尽量把磁盘恢复成原内容，避免库盘大小不一致。
            if let Err(rollback) = tokio::fs::write(&abs, &original).await {
                tracing::error!(error = %rollback, path = %abs.display(), "回滚 Markdown 文件失败");
            }
            return Err(e);
        }

        self.admin_detail(id).await
    }

    /// 一键创建 `media/images|videos|attachments` 目录（N-11）。
    pub async fn ensure_media_dirs(&self) -> AppResult<MediaDirsResult> {
        let mut created = Vec::new();
        let mut existing = Vec::new();

        for rel in MEDIA_DIRS {
            let (parent_id, name) = match rel.rsplit_once('/') {
                Some((parent, leaf)) => {
                    let parent_node =
                        self.repo().find_by_path(parent).await?.ok_or_else(|| {
                            AppError::Internal(format!("媒体父目录 {parent} 不存在"))
                        })?;
                    (parent_node.id, leaf)
                }
                None => (1, *rel),
            };

            match self.create_dir_if_missing(parent_id, name).await? {
                Some(detail) => created.push(detail),
                None => existing.push((*rel).to_string()),
            }
        }

        Ok(MediaDirsResult { created, existing })
    }

    async fn create_dir_if_missing(
        &self,
        parent_id: DriveNodeId,
        name: &str,
    ) -> AppResult<Option<DriveNodeDetail>> {
        let parent = self.require_node(parent_id).await?;
        let clean = drive_name::clean_name(name, "目录名")?;
        let path = drive_name::join_path(&parent.path, &clean.value);
        let abs = drive_storage::absolute_path(self.storage_dir(), &path)?;

        // 磁盘与数据库都要幂等：库里缺失但盘上已有同名目录时，
        // `create_dir` 会报 AlreadyExists，这时只补数据库节点即可。
        let exists_on_disk = tokio::fs::try_exists(&abs).await.unwrap_or(false);
        if !exists_on_disk {
            // `create_dir` 要求父目录已存在：media/images 等二级目录的父目录
            // 可能是从旧备份恢复的、库里有记录但盘上还没建出来。
            if let Some(parent_dir) = abs.parent() {
                tokio::fs::create_dir_all(parent_dir).await.map_err(|e| {
                    tracing::error!(error = %e, path = %parent_dir.display(), "创建媒体父目录失败");
                    AppError::Internal(format!("创建媒体父目录失败：{e}"))
                })?;
            }
            drive_storage::create_dir(&abs).await?;
        }

        let new_node = crate::repositories::sqlx::NewDriveNode {
            parent_id: Some(parent_id),
            name: clean.value,
            kind: DriveNodeKind::Dir,
            path,
            size: 0,
            mime: None,
            permission: DrivePermission::Inherit,
            sort_order: 0,
        };

        let inserted = self.repo().insert(&new_node).await;
        let id = match inserted {
            Ok(Some(id)) => id,
            Ok(None) => {
                drive_storage::cleanup_dir(&abs);
                return Ok(None);
            }
            Err(e) => {
                drive_storage::cleanup_dir(&abs);
                return Err(e);
            }
        };

        Ok(Some(self.admin_detail(id).await?))
    }

    /// 记录一次下载并返回最新计数（N-13）。
    pub async fn record_download(&self, id: DriveNodeId) -> AppResult<i64> {
        self.repo().increment_download_count(id).await
    }

    /// 组装带 Range 支持的文件流响应（N-03 ~ N-06）。
    ///
    /// 浏览器播放音视频、拖动进度条都依赖 `206 Partial Content`。
    /// 普通下载不解析 Range，避免把 `attachment` 响应拆成片段。
    pub async fn open_file_response(
        &self,
        id: DriveNodeId,
        disposition: &str,
        headers: &HeaderMap,
        count_download: bool,
    ) -> AppResult<Response> {
        let file = self.guest_open_file(id).await?;

        if count_download {
            // 下载计数失败不该阻断文件下载 —— 记日志即可。
            if let Err(e) = self.record_download(id).await {
                tracing::warn!(error = %e, id, "更新下载计数失败");
            }
        }

        let range = if disposition == "inline" {
            parse_range(
                headers.get(header::RANGE).and_then(|v| v.to_str().ok()),
                file.size,
            )?
        } else {
            None
        };

        let mut f = file.file;
        let (status, content_length, content_range, take) = match range {
            Some((start, end)) => {
                f.seek(SeekFrom::Start(start)).await.map_err(|e| {
                    tracing::error!(error = %e, "定位文件 Range 失败");
                    AppError::business(ErrorCode::InternalError)
                })?;
                let take = end - start + 1;
                (
                    StatusCode::PARTIAL_CONTENT,
                    take,
                    Some(format!("bytes {start}-{end}/{}", file.size)),
                    Some(take),
                )
            }
            None => (StatusCode::OK, file.size, None, None),
        };

        let response_body: Body = match take {
            Some(n) => Body::from_stream(ReaderStream::new(f.take(n))),
            None => Body::from_stream(ReaderStream::new(f)),
        };

        let mut response = response_body.into_response();
        *response.status_mut() = status;

        let resp_headers = response.headers_mut();
        if let Ok(v) = HeaderValue::from_str(&content_length.to_string()) {
            resp_headers.insert(header::CONTENT_LENGTH, v);
        }
        if let Some(cr) = content_range {
            if let Ok(v) = HeaderValue::from_str(&cr) {
                resp_headers.insert(header::CONTENT_RANGE, v);
            }
            resp_headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        } else if disposition == "inline" {
            resp_headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
        }
        if let Ok(v) = HeaderValue::from_str(&file.mime) {
            resp_headers.insert(header::CONTENT_TYPE, v);
        }
        let cd = drive_storage::content_disposition(disposition, &file.name);
        if let Ok(v) = HeaderValue::from_str(&cd) {
            resp_headers.insert(header::CONTENT_DISPOSITION, v);
        }
        resp_headers.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("public, max-age=300"),
        );

        Ok(response)
    }
}

fn to_search_result(hit: &SearchHit, counts: &HashMap<i64, i64>) -> FileSearchResult {
    FileSearchResult {
        id: hit.node.id,
        name: hit.node.name.clone(),
        kind: hit.node.kind,
        size: hit.node.size,
        mime: hit.node.mime.clone(),
        full_path: hit.full_path.clone(),
        parent_id: hit.node.parent_id,
        download_count: counts.get(&hit.node.id).copied().unwrap_or(0),
        updated_at: hit.node.updated_at,
    }
}

fn is_markdown_name(name: &str) -> bool {
    name.rsplit_once('.')
        .map(|(_, ext)| ext.eq_ignore_ascii_case("md"))
        .unwrap_or(false)
}

/// 解析 `Range: bytes=start-end` 头。
///
/// 返回 `(start, end)` 闭区间；`None` 表示不带 Range 或需要整文件。
/// 格式不合法或越界时返回 `416` 的调用方错误（`ParamInvalid`）。
pub fn parse_range(header: Option<&str>, size: u64) -> AppResult<Option<(u64, u64)>> {
    let Some(raw) = header else {
        return Ok(None);
    };
    let Some(spec) = raw.trim().strip_prefix("bytes=") else {
        return Err(range_invalid());
    };
    if size == 0 {
        return Err(range_invalid());
    }

    let Some((start_s, end_s)) = spec.split_once('-') else {
        return Err(range_invalid());
    };

    let start = if start_s.is_empty() {
        // 后缀范围 `bytes=-500`：取最后 500 字节。
        let suffix: u64 = end_s.parse().map_err(|_| range_invalid())?;
        if suffix == 0 {
            return Err(range_invalid());
        }
        size.saturating_sub(suffix)
    } else {
        start_s.parse().map_err(|_| range_invalid())?
    };

    let end = if end_s.is_empty() || start_s.is_empty() {
        size - 1
    } else {
        end_s.parse().map_err(|_| range_invalid())?
    };

    if start > end || start >= size {
        return Err(range_invalid());
    }

    Ok(Some((start, end.min(size - 1))))
}

fn range_invalid() -> AppError {
    AppError::business_with(ErrorCode::ParamInvalid, "Range 范围不合法")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_and_suffix_ranges() {
        assert_eq!(parse_range(Some("bytes=0-9"), 100).unwrap(), Some((0, 9)));
        assert_eq!(parse_range(Some("bytes=10-"), 100).unwrap(), Some((10, 99)));
        assert_eq!(parse_range(Some("bytes=-20"), 100).unwrap(), Some((80, 99)));
        assert_eq!(parse_range(None, 100).unwrap(), None);
    }

    #[test]
    fn clamps_range_end_to_file_size() {
        assert_eq!(
            parse_range(Some("bytes=90-999"), 100).unwrap(),
            Some((90, 99))
        );
    }

    #[test]
    fn rejects_invalid_ranges() {
        for h in [
            "items=0-9",
            "bytes=20-10",
            "bytes=100-200",
            "bytes=-0",
            "bytes=abc",
        ] {
            assert!(parse_range(Some(h), 100).is_err(), "应当拒绝 {h}");
        }
        assert!(parse_range(Some("bytes=0-1"), 0).is_err());
    }

    #[test]
    fn recognizes_markdown_extension() {
        assert!(is_markdown_name("notes.md"));
        assert!(is_markdown_name("README.MD"));
        assert!(!is_markdown_name("notes.txt"));
        assert!(!is_markdown_name("md"));
    }
}
