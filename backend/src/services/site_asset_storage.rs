//! 站点素材的落盘与读取。
//!
//! 契约 §3.6 的文件 IO 部分：
//!
//! - **流式落盘**：文件边收边写，绝不整个读入内存。
//! - **超限立即中断**并删除已写入的半截文件。
//! - **读取也走流**，不把文件读进内存。
//! - **临时文件名必须唯一**：并发上传各自写自己的临时文件，
//!   否则后到的请求会把前一个的文件顶掉，前一个 `rename` 时
//!   文件已经不在，接口返回 500。

use std::path::{Path, PathBuf};

use futures::StreamExt;
use tokio::io::AsyncWriteExt;

use crate::error::{AppError, ErrorCode};
use crate::services::image_dim;
use crate::services::site_asset;

/// 上传内容的字节流。出错时用 `AppError` 包装。
///
/// 生命周期与具体的 multipart 实现绑定 —— 用 `Box` + `'static` 会逼着
/// 把整个文件读进内存，违背"流式落盘"的要求。
pub type UploadChunks<'a> = std::pin::Pin<
    Box<dyn futures::Stream<Item = Result<axum::body::Bytes, AppError>> + Send + 'a>,
>;

/// 临时文件名的后缀。用来识别"上传中途留下的半截文件"。
pub const TEMP_SUFFIX: &str = "tmp";

/// 上传临时文件。
///
/// 临时名带随机 id —— 并发上传各自写自己的文件，互不干扰。
///
/// 用随机 id 而不是时间戳：并发下时间戳可能撞（同一毫秒），
/// 撞了就是两个请求写同一个文件，等于没修。
pub fn temp_file_name() -> String {
    format!("{}.{TEMP_SUFFIX}", site_asset::generate_asset_id())
}

/// 上传临时文件的守卫。
///
/// **作用**：无论上传走哪条失败路径（校验失败、超限中断、rename 失败），
/// 临时文件都会被删掉，不留孤儿。
///
/// 为什么用 RAII 而不是每条错误分支手动清理：
/// 错误分支一多就一定会漏掉某一条 —— 而漏掉的那条会在磁盘上留垃圾。
/// `Drop` 兜住所有路径，包括 panic。
///
/// 进程被杀（SIGKILL / 断电）时 `Drop` 不会执行 —— 那种残留靠
/// `cleanup_stale_temp_files` 在启动时扫掉。
pub struct TempFileGuard {
    path: PathBuf,
    /// 已经转成正式名之后就不再归本守卫管了。
    disarmed: bool,
}

impl TempFileGuard {
    /// 在指定目录里建一个唯一的临时文件守卫。
    ///
    /// 注意：**只构造守卫，不创建文件** —— 真正建文件在 `store_asset` 里，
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

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if self.disarmed {
            return;
        }
        cleanup(&self.path);
    }
}

/// 清理磁盘上残留的临时文件。
///
/// 上传中途进程被杀时 `Drop` 不会执行，临时文件会留在磁盘上。
/// 启动时扫一遍，避免磁盘被垃圾文件慢慢填满。
///
/// 只删**当前日期目录**下、名字符合临时文件形态的文件 ——
/// 不递归扫整个存储根，也不碰别人的文件。
pub async fn cleanup_stale_temp_files(dir: &Path) {
    let Ok(mut entries) = tokio::fs::read_dir(dir).await else {
        // 目录还不存在说明还没上传过，不是错误。
        return;
    };

    let mut removed = 0usize;

    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();

        if !path.is_file() {
            continue;
        }

        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };

        if !is_temp_file_name(name) {
            continue;
        }

        match tokio::fs::remove_file(&path).await {
            Ok(()) => removed += 1,
            Err(e) => {
                tracing::warn!(error = %e, path = %path.display(), "清理残留临时文件失败");
            }
        }
    }

    if removed > 0 {
        tracing::info!(count = removed, dir = %dir.display(), "已清理残留的素材临时文件");
    }
}

/// 判断文件名是不是本模块生成的临时文件。
///
/// 形态：`sa_` + 16 hex + `.tmp`。
fn is_temp_file_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(TEMP_SUFFIX) else {
        return false;
    };
    site_asset::is_valid_asset_filename(stem)
}

/// 落盘一个素材文件。
///
/// `chunks` 是上传内容的字节流。写入过程中：
/// - 超过 `max_bytes` 立即中断，删除半截文件，返回 `10005`。
/// - 磁盘写入失败同样清理半截文件，返回 `60003`。
///
/// 返回落盘后的元数据。
///
/// **清理责任在调用方**（`TempFileGuard`）：本函数出错时**不删**文件，
/// 由守卫在 drop 时统一删掉。这样错误分支不必各自记得清理 ——
/// 漏一条就会在磁盘上留垃圾。
pub async fn store_asset(
    chunks: &mut UploadChunks<'_>,
    target: &Path,
    max_bytes: usize,
) -> Result<site_asset::StoredAsset, AppError> {
    // 落盘与探测**同时进行**：边收边写，文件内容一个字节都不丢；
    // 另外留一份**有上限**的头部副本用于嗅探类型与探测像素尺寸。
    //
    // 为什么要有上限？multipart 的 chunk 可能很大，全留在内存里
    // 就等于"整个文件读进内存"，违背流式落盘的要求。
    // 上限取 `PROBE_LEN` —— 嗅探只要 32 字节，尺寸探测要更多
    // （JPEG 的 SOF 段位置不定，实测可到几 KB 处）。
    let mut file = tokio::fs::File::create(target).await.map_err(|e| {
        tracing::error!(error = %e, path = %target.display(), "创建素材文件失败");
        AppError::business(ErrorCode::InternalError)
    })?;

    let mut probe: Vec<u8> = Vec::with_capacity(PROBE_LEN);
    let mut written: u64 = 0;

    // 边收边写，超过上限就中断。
    while let Some(item) = chunks.next().await {
        let chunk = item?;

        written += chunk.len() as u64;

        if written > max_bytes as u64 {
            return Err(AppError::business_with(
                ErrorCode::PayloadTooLarge,
                "图片大小不能超过 5 MB",
            ));
        }

        if let Err(e) = file.write_all(&chunk).await {
            tracing::error!(error = %e, "写入素材文件失败");
            return Err(AppError::business(ErrorCode::InternalError));
        }

        // 探测副本只留头部 —— 超出的部分对探测没用。
        if probe.len() < PROBE_LEN {
            let take = PROBE_LEN - probe.len();
            probe.extend_from_slice(&chunk[..take.min(chunk.len())]);
        }
    }

    if let Err(e) = file.flush().await {
        tracing::error!(error = %e, "刷新素材文件失败");
        return Err(AppError::business(ErrorCode::InternalError));
    }
    drop(file);

    // 嗅探与尺寸探测都基于已经落盘的那份头部副本。
    let Some(image_type) = site_asset::sniff_image_type(&probe) else {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "文件不是有效的图片",
        ));
    };

    // 像素尺寸校验。声明超过上限就拒 —— 这是防解压炸弹的关键一道。
    let dimensions = image_dim::probe(&probe);
    if let Some(dims) = dimensions {
        if dims.width > site_asset::MAX_IMAGE_DIMENSION
            || dims.height > site_asset::MAX_IMAGE_DIMENSION
        {
            return Err(AppError::business_with(
                ErrorCode::ValidationFailed,
                format!(
                    "图片尺寸不能超过 {}×{} 像素",
                    site_asset::MAX_IMAGE_DIMENSION,
                    site_asset::MAX_IMAGE_DIMENSION
                ),
            ));
        }
    }

    Ok(site_asset::StoredAsset {
        url: String::new(),
        path: String::new(),
        filename: String::new(),
        mime: image_type.mime.to_string(),
        size: written,
        width: dimensions.map(|d| d.width),
        height: dimensions.map(|d| d.height),
    })
}

/// 探测尺寸要读的字节数。
///
/// 嗅探只要 32 字节，但 JPEG 的 SOF 段位置不定 —— 大头文件（EXIF 塞满）
/// 里 SOF 可能落在几 KB 处。64 KiB 足够覆盖常见情况，且仍远小于
/// 单文件 5 MiB 上限，不会把整个文件读进内存。
const PROBE_LEN: usize = 64 * 1024;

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
