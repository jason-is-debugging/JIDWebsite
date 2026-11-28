//! 网盘的磁盘操作。
//!
//! 契约数据模型文档 §1.1（磁盘布局）与 §1.2（创建时机）。
//!
//! 三条硬规则：
//!
//! - **磁盘先、数据库后**。磁盘操作失败即中止，不写数据库 ——
//!   反过来会产生"库里有、盘上没有"的幽灵节点。
//! - **路径安全**：落盘前必经 [`crate::services::drive_name::resolve_within_root`]。
//! - **流式**：上传边收边写，下载边读边发，都不整个读进内存。

use std::path::{Path, PathBuf};

use crate::error::{AppError, ErrorCode};
use crate::services::drive_name::{self, DRIVE_SUBDIR};

/// 网盘存储根。`STORAGE_DIR/drive/`。
pub fn drive_root(storage_dir: &Path) -> PathBuf {
    storage_dir.join(DRIVE_SUBDIR)
}

/// 确保网盘存储根存在。
///
/// 只保证**根目录本身**存在 —— `media/images` 这类子目录是管理员建的，
/// 服务端不预建（数据模型 §1.1）。
pub async fn ensure_root(storage_dir: &Path) -> Result<(), AppError> {
    let root = drive_root(storage_dir);

    tokio::fs::create_dir_all(&root).await.map_err(|e| {
        tracing::error!(error = %e, path = %root.display(), "创建网盘存储根失败");
        AppError::business(ErrorCode::InternalError)
    })
}

/// 由相对路径算出绝对路径，并做根内校验。
pub fn absolute_path(storage_dir: &Path, relative_path: &str) -> Result<PathBuf, AppError> {
    drive_name::resolve_within_root(&drive_root(storage_dir), relative_path)
}

/// 按扩展名推断 MIME 类型。
///
/// 契约 B-16：按扩展名推断，不引入文件头嗅探依赖。
///
/// **不信任客户端的 `Content-Type`** —— 扩展名取自清洗后的文件名，
/// 是服务端自己算出来的。
pub fn mime_for_name(name: &str) -> Option<String> {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .filter(|e| !e.is_empty())?;

    mime_for_extension(&ext).map(str::to_string)
}

/// 扩展名 → MIME。
///
/// 只覆盖常见类型。表外的返回 `None` —— 调用方回落到
/// `application/octet-stream`。
pub fn mime_for_extension(ext: &str) -> Option<&'static str> {
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();

    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "avif" => "image/avif",
        "heic" => "image/heic",
        "tif" | "tiff" => "image/tiff",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mov" => "video/quicktime",
        "avi" => "video/x-msvideo",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "ogg" => "audio/ogg",
        "m4a" => "audio/mp4",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "json" => "application/json",
        "xml" => "application/xml",
        "zip" => "application/zip",
        "gz" => "application/gzip",
        "tar" => "application/x-tar",
        "7z" => "application/x-7z-compressed",
        "rar" => "application/vnd.rar",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "epub" => "application/epub+zip",
        "ics" => "text/calendar",
        "rs" => "text/x-rust",
        "toml" => "application/toml",
        "yaml" => "application/yaml",
        _ => return None,
    };

    Some(mime)
}

/// 创建目录（父目录必须已存在）。
pub async fn create_dir(path: &Path) -> Result<(), AppError> {
    tokio::fs::create_dir(path).await.map_err(|e| {
        tracing::error!(error = %e, path = %path.display(), "创建网盘目录失败");
        AppError::business(ErrorCode::InternalError)
    })
}

/// 重命名磁盘条目。
pub async fn rename(from: &Path, to: &Path) -> Result<(), AppError> {
    tokio::fs::rename(from, to).await.map_err(|e| {
        tracing::error!(error = %e, from = %from.display(), to = %to.display(), "重命名网盘条目失败");
        AppError::business(ErrorCode::InternalError)
    })
}

/// 移动磁盘条目（跨目录）。
pub async fn move_entry(from: &Path, to: &Path) -> Result<(), AppError> {
    tokio::fs::rename(from, to).await.map_err(|e| {
        tracing::error!(error = %e, from = %from.display(), to = %to.display(), "移动网盘条目失败");
        AppError::business(ErrorCode::InternalError)
    })
}

/// 删除磁盘条目。目录递归删，文件直接删。
pub async fn remove(path: &Path, is_dir: bool) -> Result<(), AppError> {
    let result = if is_dir {
        tokio::fs::remove_dir_all(path).await
    } else {
        tokio::fs::remove_file(path).await
    };

    result.map_err(|e| {
        tracing::error!(error = %e, path = %path.display(), "删除网盘条目失败");
        AppError::business(ErrorCode::InternalError)
    })
}

/// 打开文件用于流式返回。
///
/// 文件不存在返回 404（`30002`）—— 不是 500。
/// 这是运维问题（库有盘无）不是用户错误。
pub async fn open_file(path: &Path) -> Result<tokio::fs::File, AppError> {
    tokio::fs::File::open(path).await.map_err(|e| {
        tracing::warn!(error = %e, path = %path.display(), "网盘文件在磁盘上不存在");
        AppError::business_with(ErrorCode::ResourceNotVisible, "文件不存在")
    })
}

/// 读磁盘上的实际字节数。
pub async fn file_size(path: &Path) -> Result<u64, AppError> {
    let meta = tokio::fs::metadata(path).await.map_err(|e| {
        tracing::warn!(error = %e, path = %path.display(), "读取网盘文件大小失败");
        AppError::business_with(ErrorCode::ResourceNotVisible, "文件不存在")
    })?;

    Ok(meta.len())
}

/// 删除半截文件。失败只记日志 —— 主错误已经要返回了。
pub fn cleanup_file(path: &Path) {
    if let Err(e) = std::fs::remove_file(path) {
        if e.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!(error = %e, path = %path.display(), "清理半截文件失败");
        }
    }
}

/// 删除残留的空目录。用于"建目录成功但库写失败"的补偿。
pub fn cleanup_dir(path: &Path) {
    if let Err(e) = std::fs::remove_dir(path) {
        if e.kind() != std::io::ErrorKind::NotFound {
            tracing::warn!(error = %e, path = %path.display(), "清理空目录失败");
        }
    }
}

/// 构造 `Content-Disposition` 头的值。
///
/// **双写** `filename=` 与 `filename*=`：老客户端读前者，
/// 支持 RFC 5987 的现代浏览器读后者。中文文件名只靠 `filename=` 会乱码。
pub fn content_disposition(disposition: &str, filename: &str) -> String {
    let sanitized = sanitize_header_filename(filename);
    let encoded = percent_encode_filename(filename);

    format!("{disposition}; filename=\"{sanitized}\"; filename*=UTF-8''{encoded}")
}

/// 把文件名里的引号与换行去掉，防止头注入。
fn sanitize_header_filename(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != '\\')
        .collect()
}

/// RFC 5987 的 percent-encoding。
///
/// 只编码 `attr-char` 之外的部分，其余（字母数字与 `-_.!~*'()`）原样保留。
fn percent_encode_filename(name: &str) -> String {
    let mut out = String::with_capacity(name.len());

    for byte in name.as_bytes() {
        let c = *byte as char;
        if c.is_ascii_alphanumeric()
            || matches!(c, '-' | '_' | '.' | '!' | '~' | '*' | '\'' | '(' | ')')
        {
            out.push(c);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drive_root_is_under_storage_dir() {
        let root = drive_root(Path::new("/tmp/jid-storage"));
        assert_eq!(root, PathBuf::from("/tmp/jid-storage/drive"));
    }

    /// 存储根不存在时，`ensure_root` 要自己把它建出来。
    ///
    /// 这是真实部署场景：全新服务器上 `STORAGE_DIR/drive/` 并不存在，
    /// 服务端必须自建，否则管理员第一次建目录就撞 500。
    ///
    /// 集成测试自己预先建好了存储目录，永远走不到这条路径 ——
    /// 这个单测就是那道缺失的防线。
    #[tokio::test]
    async fn ensure_root_creates_missing_drive_directory() {
        let base = std::env::temp_dir().join(format!(
            "jid-ensure-root-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&base);

        // 前置条件：存储根本身不存在。
        assert!(!base.exists(), "测试前提：存储根应当不存在");

        ensure_root(&base).await.expect("ensure_root 应当成功");

        let root = drive_root(&base);
        assert!(root.is_dir(), "网盘存储根应当被创建：{}", root.display());
        assert_eq!(root, base.join("drive"));

        let _ = std::fs::remove_dir_all(&base);
    }

    /// 存储根已经存在时，`ensure_root` 应当是幂等的 —— 不报错也不删东西。
    #[tokio::test]
    async fn ensure_root_is_idempotent_when_directory_already_exists() {
        let base = std::env::temp_dir().join(format!(
            "jid-ensure-root-idem-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&base);

        ensure_root(&base).await.expect("首次 ensure_root 应当成功");
        ensure_root(&base)
            .await
            .expect("重复 ensure_root 也应当成功");

        assert!(drive_root(&base).is_dir());

        let _ = std::fs::remove_dir_all(&base);
    }

    /// 路径落在已有文件上时，`ensure_root` 要报错而不是静默成功。
    ///
    /// `STORAGE_DIR` 被误配成某个文件的路径时，`create_dir_all` 会失败 ——
    /// 启动必须报错，不能带着坏状态继续跑。
    #[tokio::test]
    async fn ensure_root_fails_when_storage_dir_is_a_file() {
        let base = std::env::temp_dir().join(format!(
            "jid-ensure-root-file-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_file(&base);
        std::fs::write(&base, b"not a directory").expect("应当能写测试文件");

        let err = ensure_root(&base).await.expect_err("应当失败");
        assert_eq!(err.code(), crate::error::ErrorCode::InternalError);

        let _ = std::fs::remove_file(&base);
    }

    #[test]
    fn infers_mime_from_extension() {
        assert_eq!(mime_for_name("a.png").as_deref(), Some("image/png"));
        assert_eq!(mime_for_name("a.PNG").as_deref(), Some("image/png"));
        assert_eq!(mime_for_name("a.pdf").as_deref(), Some("application/pdf"));
        assert_eq!(mime_for_name("a.mp4").as_deref(), Some("video/mp4"));
    }

    #[test]
    fn infers_mime_for_multi_dot_names() {
        assert_eq!(
            mime_for_name("a.tar.gz").as_deref(),
            Some("application/gzip")
        );
        assert_eq!(mime_for_name("my.photo.png").as_deref(), Some("image/png"));
    }

    #[test]
    fn unknown_extension_has_no_mime() {
        assert_eq!(mime_for_name("a.unknownext"), None);
        assert_eq!(mime_for_name("noext"), None);
        assert_eq!(mime_for_name(".hidden"), None);
    }

    #[test]
    fn content_disposition_has_both_forms() {
        let cd = content_disposition("attachment", "cover.png");
        assert!(cd.starts_with("attachment;"));
        assert!(cd.contains("filename=\"cover.png\""));
        assert!(cd.contains("filename*=UTF-8''cover.png"));
    }

    #[test]
    fn content_disposition_encodes_chinese_name() {
        let cd = content_disposition("inline", "报告.pdf");
        // 原始中文不出现在 filename= 里（用 ASCII 兜底），只出现在 percent-encoding 里
        assert!(cd.contains("filename*=UTF-8''%E6%8A%A5%E5%91%8A.pdf"));
    }

    #[test]
    fn content_disposition_strips_quotes_and_controls() {
        let cd = content_disposition("attachment", "a\"b\r\nc.txt");
        assert!(!cd.contains('\r'));
        assert!(!cd.contains('\n'));
        // 引号被剔除，不会提前闭合 filename="..."
        let quoted = cd.split("filename=\"").nth(1).unwrap();
        let name_part = quoted.split('"').next().unwrap();
        assert!(!name_part.contains('"'));
    }

    #[test]
    fn percent_encoding_keeps_safe_characters() {
        assert_eq!(percent_encode_filename("a-b_c.d~e"), "a-b_c.d~e");
        assert_eq!(percent_encode_filename("a b"), "a%20b");
        assert_eq!(percent_encode_filename("a/b"), "a%2Fb");
    }
}
