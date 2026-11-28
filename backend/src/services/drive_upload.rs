//! 网盘文件上传。
//!
//! 契约后台 §1.5 的文件 IO 部分：
//!
//! - **流式落盘**：文件边收边写，绝不整个读入内存。
//! - **两阶段写入**：先写临时文件，全部成功才 `rename` 成正式名。
//!   上传失败不留下半截文件（需求 §5.4）。
//! - **超限中断**：超过 `DRIVE_UPLOAD_MAX_SIZE` 立刻停，删掉半截文件。

use std::path::{Path, PathBuf};

use futures::StreamExt;
use tokio::io::AsyncWriteExt;

use crate::error::{AppError, ErrorCode};
use crate::services::drive_storage;

/// 上传内容的字节流。出错时用 `AppError` 包装。
///
/// 生命周期与具体的 multipart 实现绑定 —— 用 `Box` + `'static` 会逼着
/// 把整个文件读进内存，违背"流式落盘"的要求。
pub type DriveUploadChunks<'a> =
    std::pin::Pin<Box<dyn futures::Stream<Item = Result<axum::body::Bytes, AppError>> + Send + 'a>>;

/// 临时文件后缀。
pub const DRIVE_TEMP_SUFFIX: &str = "tmp";

/// 上传结果。
#[derive(Debug, Clone)]
pub struct StoredUpload {
    /// 落盘后的字节数。
    pub size: u64,
    /// 落盘到的绝对路径。
    pub path: PathBuf,
}

/// 临时文件守卫。
///
/// **作用**：无论上传走哪条失败路径（校验失败、超限中断、rename 失败），
/// 临时文件都会被删掉，不留孤儿。
///
/// 为什么用 RAII 而不是每条错误分支手动清理：
/// 错误分支一多就一定会漏掉某一条 —— 而漏掉的那条会在磁盘上留垃圾。
/// `Drop` 兜住所有路径，包括 panic。
pub struct DriveTempFileGuard {
    path: PathBuf,
    /// 已经转成正式名之后就不再归本守卫管了。
    disarmed: bool,
}

impl DriveTempFileGuard {
    /// 在指定目录里建一个唯一的临时文件守卫。
    ///
    /// 注意：**只构造守卫，不创建文件** —— 真正建文件在 [`store_upload`] 里，
    /// 因为要边收边写。
    pub fn new(dir: &Path) -> Self {
        Self {
            path: dir.join(temp_file_name()),
            disarmed: false,
        }
    }

    /// 临时文件的完整路径。
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// 解除守卫 —— 调用方已经成功把它转成正式名，之后不该再删。
    pub fn disarm(&mut self) {
        self.disarmed = true;
    }
}

impl Drop for DriveTempFileGuard {
    fn drop(&mut self) {
        if self.disarmed {
            return;
        }
        drive_storage::cleanup_file(&self.path);
    }
}

/// 临时文件名。带随机 id —— 并发上传各自写自己的文件，互不干扰。
pub fn temp_file_name() -> String {
    let mut buf = [0u8; 8];
    rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut buf);

    let mut name = String::with_capacity(DRIVE_TEMP_SUFFIX.len() + 17);
    name.push_str("upload_");
    for b in buf {
        name.push_str(&format!("{b:02x}"));
    }
    name.push('.');
    name.push_str(DRIVE_TEMP_SUFFIX);
    name
}

/// 流式落盘一个上传文件。
///
/// `chunks` 是上传内容的字节流。写入过程中：
/// - 超过 `max_bytes` 立即中断，返回 `10005`。
/// - 磁盘写入失败返回 `60003`。
///
/// **清理责任在调用方**（[`DriveTempFileGuard`]）：本函数出错时**不删**文件，
/// 由守卫在 drop 时统一删掉。这样错误分支不必各自记得清理 ——
/// 漏一条就会在磁盘上留垃圾。
pub async fn store_upload(
    chunks: &mut DriveUploadChunks<'_>,
    target: &Path,
    max_bytes: usize,
) -> Result<StoredUpload, AppError> {
    let mut file = tokio::fs::File::create(target).await.map_err(|e| {
        tracing::error!(error = %e, path = %target.display(), "创建网盘文件失败");
        AppError::business(ErrorCode::InternalError)
    })?;

    let mut written: u64 = 0;

    while let Some(item) = chunks.next().await {
        let chunk = item?;

        written += chunk.len() as u64;

        if written > max_bytes as u64 {
            return Err(AppError::business_with(
                ErrorCode::PayloadTooLarge,
                "文件大小不能超过 100 MB",
            ));
        }

        if let Err(e) = file.write_all(&chunk).await {
            tracing::error!(error = %e, "写入网盘文件失败");
            return Err(AppError::business(ErrorCode::InternalError));
        }
    }

    if let Err(e) = file.flush().await {
        tracing::error!(error = %e, "刷新网盘文件失败");
        return Err(AppError::business(ErrorCode::InternalError));
    }

    drop(file);

    Ok(StoredUpload {
        size: written,
        path: target.to_path_buf(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn temp_file_names_are_unique() {
        let names: HashSet<String> = (0..500).map(|_| temp_file_name()).collect();
        assert_eq!(names.len(), 500);
    }

    #[test]
    fn temp_file_name_has_expected_shape() {
        let name = temp_file_name();
        assert!(name.starts_with("upload_"));
        assert!(name.ends_with(".tmp"));
    }
}
