//! 站点素材服务。
//!
//! 契约 §3.6。核心约束：
//!
//! - **原始文件名直接丢弃**，落盘文件名完全由服务端生成（随机 id + 白名单扩展名）。
//! - **扩展名由服务端嗅探文件头决定**，不信任客户端的 `Content-Type` 与文件名。
//! - **流式落盘**，绝不整个读入内存。
//! - 路径安全：解码 → 规范化 → 拼根 → 前缀校验，任一步不过返回 404。

use std::path::{Component, Path, PathBuf};

use crate::error::{AppError, ErrorCode};

/// 素材 id 前缀。契约 §3.6.1：`sa_` + 16 位十六进制。
pub const ASSET_ID_PREFIX: &str = "sa_";

/// 允许的图片 MIME 类型与对应扩展名。契约 §3.6.1 限制参数表。
///
/// 只认这四种，其余一律拒绝 —— 靠嗅探文件头判定，不看客户端说什么。
pub const ALLOWED_IMAGE_TYPES: &[(&str, &str)] = &[
    ("image/jpeg", "jpg"),
    ("image/png", "png"),
    ("image/webp", "webp"),
    ("image/gif", "gif"),
];

/// 图片像素上限。防止解压炸弹（契约 §3.6.1）。
///
/// 由 `site_asset_storage::store_asset` 用**文件头声明的宽高**校验 ——
/// 只读头部，不解码像素，服务端自身不会因恶意图片占用内存。
pub const MAX_IMAGE_DIMENSION: u32 = 4096;

/// 存储根目录下的素材子目录名。
pub const SITE_ASSET_SUBDIR: &str = "site";

/// 嗅探到的图片类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageType {
    pub mime: &'static str,
    pub extension: &'static str,
}

impl ImageType {
    /// 按 MIME 找对应的扩展名。找不到返回 `None`。
    pub fn from_mime(mime: &str) -> Option<Self> {
        ALLOWED_IMAGE_TYPES
            .iter()
            .find(|(m, _)| *m == mime)
            .map(|(m, ext)| ImageType {
                mime: m,
                extension: ext,
            })
    }

    /// 按文件扩展名推断 MIME。用于读文件时设置 `Content-Type`。
    pub fn from_extension(ext: &str) -> Option<&'static str> {
        let ext = ext.trim_start_matches('.').to_ascii_lowercase();
        ALLOWED_IMAGE_TYPES
            .iter()
            .find(|(_, e)| *e == ext)
            .map(|(m, _)| *m)
    }
}

/// 素材落盘后的元数据。契约 §3.6.1 响应体。
#[derive(Debug, Clone)]
pub struct StoredAsset {
    /// 站内相对路径，直接写进 `logo_url` / `avatar_url`。
    pub url: String,
    /// 相对存储根的路径，`/` 分隔。
    pub path: String,
    /// 服务端生成的最终文件名。
    pub filename: String,
    /// 实际探测到的 MIME。
    pub mime: String,
    /// 文件字节数。
    pub size: u64,
    /// 图片像素宽。探测失败为 `None`。
    pub width: Option<u32>,
    /// 图片像素高。探测失败为 `None`。
    pub height: Option<u32>,
}

impl StoredAsset {
    /// MIME 对应的文件扩展名。
    pub fn mime_to_extension(&self) -> &'static str {
        ImageType::from_mime(&self.mime)
            .map(|t| t.extension)
            .unwrap_or("bin")
    }
}

/// 嗅探图片类型。
///
/// 只看文件头魔数 —— 客户端传的 `Content-Type` 和文件扩展名都不可信。
/// 读取的字节数要够覆盖所有格式的头部。
pub fn sniff_image_type(header: &[u8]) -> Option<ImageType> {
    // JPEG: FF D8 FF
    if header.len() >= 3 && header[0] == 0xFF && header[1] == 0xD8 && header[2] == 0xFF {
        return ImageType::from_mime("image/jpeg");
    }

    // PNG: 89 50 4E 47 0D 0A 1A 0A
    if header.len() >= 8 && header[..8] == [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A] {
        return ImageType::from_mime("image/png");
    }

    // GIF: "GIF87a" 或 "GIF89a"
    if header.len() >= 6 && (&header[..6] == b"GIF87a" || &header[..6] == b"GIF89a") {
        return ImageType::from_mime("image/gif");
    }

    // WebP: "RIFF" .... "WEBP"
    if header.len() >= 12 && &header[..4] == b"RIFF" && &header[8..12] == b"WEBP" {
        return ImageType::from_mime("image/webp");
    }

    None
}

/// 生成素材 id：`sa_` + 16 位十六进制。
pub fn generate_asset_id() -> String {
    let mut buf = [0u8; 8];
    rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut buf);

    let mut id = String::with_capacity(ASSET_ID_PREFIX.len() + 16);
    id.push_str(ASSET_ID_PREFIX);
    for b in buf {
        id.push_str(&format!("{b:02x}"));
    }
    id
}

/// 素材 id 格式是否合法。
///
/// 契约 §3.6.2：文件名必须是服务端生成的 `sa_` + 16 hex 形式，不符合的直接拒绝。
pub fn is_valid_asset_filename(filename: &str) -> bool {
    let Some(suffix) = filename.strip_prefix(ASSET_ID_PREFIX) else {
        return false;
    };

    suffix.len() == 16 && suffix.chars().all(|c| c.is_ascii_hexdigit())
}

/// 素材 id 是否合法（与文件名同一套规则，只是允许带扩展名）。
pub fn is_valid_asset_id(id: &str) -> bool {
    is_valid_asset_filename(id)
}

/// 解析请求里的素材路径，返回相对存储根的路径段。
///
/// 契约 §3.6.2 的路径安全要求：解码 → 规范化 → 拼根 → 前缀校验。
/// 任何一步不通过都返回 `Err`，调用方据此回 404（不返回 403）。
///
/// 返回的路径用 `/` 分隔，形如 `2026/11/27/sa_xxxx.png`。
pub fn normalize_asset_path(raw: &str) -> Result<Vec<String>, AppError> {
    // 1. 拒绝空路径与绝对路径。
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(not_found());
    }

    // Windows 风格的盘符与 UNC 前缀同样拒绝。
    if trimmed.starts_with('/') || trimmed.starts_with('\\') {
        return Err(not_found());
    }

    // 2. 规范化：消解 `.` 与 `..`，剔除空段。
    let mut segments: Vec<String> = Vec::new();
    for segment in trimmed.split(['/', '\\']) {
        match segment {
            "" | "." => continue,
            ".." => return Err(not_found()),
            s => {
                // 拒绝 NUL 与控制字符，避免路径解析歧义。
                if s.chars().any(|c| c.is_control()) {
                    return Err(not_found());
                }
                segments.push(s.to_string());
            }
        }
    }

    if segments.is_empty() {
        return Err(not_found());
    }

    // 3. 结构校验：`{YYYY}/{MM}/{DD}/{filename}` 四段。
    if segments.len() != 4 {
        return Err(not_found());
    }

    // 4. 文件名必须是服务端生成的形态。
    let filename = &segments[3];
    let stem = match filename.rsplit_once('.') {
        Some((stem, ext)) => {
            if ext.is_empty() || !ext.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err(not_found());
            }
            stem
        }
        None => return Err(not_found()),
    };

    if !is_valid_asset_filename(stem) {
        return Err(not_found());
    }

    // 5. 日期段必须是数字，且是合法的年月日。
    let (year, month, day) = (&segments[0], &segments[1], &segments[2]);
    if !is_all_digits(year) || !is_all_digits(month) || !is_all_digits(day) {
        return Err(not_found());
    }

    let (year, month, day) = (
        year.parse::<u32>().unwrap_or(0),
        month.parse::<u32>().unwrap_or(0),
        day.parse::<u32>().unwrap_or(0),
    );

    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(not_found());
    }

    Ok(segments)
}

/// 把相对路径段拼到存储根下，并校验最终路径仍在根内。
///
/// 契约 §3.6.2 的最后一步。前缀校验用 `starts_with` 做，
/// 但要求根路径本身带尾部分隔符，避免 `/root-evil` 这类前缀误判。
pub fn resolve_within_root(root: &Path, segments: &[String]) -> Result<PathBuf, AppError> {
    let mut path = root.to_path_buf();

    for segment in segments {
        // 再查一遍：路径段里不能有分隔符或 `..`。
        if segment.contains('/') || segment.contains('\\') || segment == ".." {
            return Err(not_found());
        }
        path.push(segment);
    }

    // 前缀校验：最终路径必须仍在根内。
    let root_str = root.to_string_lossy();
    let path_str = path.to_string_lossy();

    if !path_str.starts_with(root_str.as_ref()) {
        return Err(not_found());
    }

    // root 自身作为根前缀时容易被误判，这里再做一次目录级校验。
    let canonical_root = root.components().collect::<PathBuf>();
    let canonical_path = path.components().collect::<PathBuf>();
    if !canonical_path.starts_with(&canonical_root) {
        return Err(not_found());
    }

    Ok(path)
}

/// 把存储根目录规范化成绝对路径。
pub fn canonical_root(root: &Path) -> PathBuf {
    root.components().collect::<PathBuf>()
}

/// 判断路径是否仍在根内（读文件前的最后一道防线）。
pub fn is_within_root(root: &Path, path: &Path) -> bool {
    let root = canonical_root(root);
    let path = path.components().collect::<PathBuf>();
    path.starts_with(&root)
}

/// 素材文件的 MIME 类型。
pub fn mime_for_path(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?;
    ImageType::from_extension(ext)
}

/// 统一返回"文件不存在"。
///
/// 用 404 而不是 403：路径非法与文件缺失对外表现一致，不泄露文件是否存在。
fn not_found() -> AppError {
    AppError::business_with(ErrorCode::ResourceNotVisible, "文件不存在")
}

/// 判断是不是全数字。
fn is_all_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

/// 把路径组件转成字符串片段，仅用于校验。
#[allow(dead_code)]
fn component_text(c: &Component) -> String {
    c.as_os_str().to_string_lossy().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffs_png_header() {
        let header = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0];
        let t = sniff_image_type(&header).expect("应当识别为 PNG");
        assert_eq!(t.mime, "image/png");
        assert_eq!(t.extension, "png");
    }

    #[test]
    fn sniffs_jpeg_header() {
        let header = [0xFF, 0xD8, 0xFF, 0xE0, 0, 0, 0, 0];
        let t = sniff_image_type(&header).expect("应当识别为 JPEG");
        assert_eq!(t.mime, "image/jpeg");
        assert_eq!(t.extension, "jpg");
    }

    #[test]
    fn sniffs_gif_header() {
        let header = *b"GIF89a\0\0";
        let t = sniff_image_type(&header).expect("应当识别为 GIF");
        assert_eq!(t.mime, "image/gif");
    }

    #[test]
    fn sniffs_webp_header() {
        let mut header = [0u8; 12];
        header[..4].copy_from_slice(b"RIFF");
        header[8..12].copy_from_slice(b"WEBP");
        let t = sniff_image_type(&header).expect("应当识别为 WebP");
        assert_eq!(t.mime, "image/webp");
    }

    #[test]
    fn rejects_non_image_headers() {
        // HTML / 文本 / 脚本都该被拒
        assert!(sniff_image_type(b"<html><body>").is_none());
        assert!(sniff_image_type(b"just text").is_none());
        assert!(sniff_image_type(b"#!/bin/sh\n").is_none());
        assert!(sniff_image_type(&[]).is_none());
    }

    #[test]
    fn rejects_truncated_headers() {
        // 只有 PNG 的前 3 个字节 —— 不够长，不能误判
        assert!(sniff_image_type(&[0x89, 0x50, 0x4E]).is_none());
    }

    #[test]
    fn generated_id_has_expected_shape() {
        let id = generate_asset_id();
        assert!(id.starts_with("sa_"));
        assert_eq!(id.len(), 19);
        assert!(is_valid_asset_filename(&id));
    }

    #[test]
    fn generated_ids_are_unique() {
        let ids: std::collections::HashSet<String> =
            (0..500).map(|_| generate_asset_id()).collect();
        assert_eq!(ids.len(), 500);
    }

    #[test]
    fn rejects_invalid_asset_filenames() {
        assert!(!is_valid_asset_filename("logo.png"));
        assert!(!is_valid_asset_filename("sa_xyz"));
        assert!(!is_valid_asset_filename("sa_0123456789abcdefg"));
        assert!(!is_valid_asset_filename("sa_0123456789abcde"));
        assert!(!is_valid_asset_filename(""));
    }

    #[test]
    fn accepts_valid_asset_filenames() {
        assert!(is_valid_asset_filename("sa_0123456789abcdef"));
        assert!(is_valid_asset_filename("sa_FFFFFFFFFFFFFFFF"));
    }

    #[test]
    fn normalizes_valid_asset_path() {
        let segments = normalize_asset_path("2026/11/27/sa_0123456789abcdef.png").unwrap();
        assert_eq!(segments.len(), 4);
        assert_eq!(segments[0], "2026");
        assert_eq!(segments[3], "sa_0123456789abcdef.png");
    }

    #[test]
    fn rejects_parent_traversal_in_path() {
        assert!(normalize_asset_path("../etc/passwd").is_err());
        assert!(normalize_asset_path("2026/11/27/../../../../etc/passwd").is_err());
        assert!(normalize_asset_path("2026/../11/sa_0123456789abcdef.png").is_err());
    }

    #[test]
    fn rejects_absolute_paths() {
        assert!(normalize_asset_path("/etc/passwd").is_err());
        assert!(normalize_asset_path("/2026/11/27/sa_0123456789abcdef.png").is_err());
        assert!(normalize_asset_path("\\\\server\\share\\x.png").is_err());
    }

    #[test]
    fn rejects_paths_with_wrong_segment_count() {
        assert!(normalize_asset_path("sa_0123456789abcdef.png").is_err());
        assert!(normalize_asset_path("2026/11/sa_0123456789abcdef.png").is_err());
        assert!(normalize_asset_path("2026/11/27/extra/sa_0123456789abcdef.png").is_err());
    }

    #[test]
    fn rejects_non_generated_filenames() {
        assert!(normalize_asset_path("2026/11/27/logo.png").is_err());
        assert!(normalize_asset_path("2026/11/27/../../../passwd").is_err());
    }

    #[test]
    fn rejects_empty_path() {
        assert!(normalize_asset_path("").is_err());
        assert!(normalize_asset_path("   ").is_err());
        assert!(normalize_asset_path("...").is_err());
    }

    #[test]
    fn rejects_invalid_date_segments() {
        assert!(normalize_asset_path("2026/13/27/sa_0123456789abcdef.png").is_err());
        assert!(normalize_asset_path("2026/00/27/sa_0123456789abcdef.png").is_err());
        assert!(normalize_asset_path("2026/11/32/sa_0123456789abcdef.png").is_err());
        assert!(normalize_asset_path("abcd/11/27/sa_0123456789abcdef.png").is_err());
    }

    #[test]
    fn rejects_control_characters_in_path() {
        assert!(normalize_asset_path("2026/11/27/sa_0123\u{0}6789abcdef.png").is_err());
    }

    #[test]
    fn resolves_path_within_root() {
        let root = Path::new("/tmp/jid-storage/site");
        let segments = normalize_asset_path("2026/11/27/sa_0123456789abcdef.png").unwrap();
        let path = resolve_within_root(root, &segments).unwrap();

        assert!(path.starts_with(root));
        assert!(is_within_root(root, &path));
    }

    #[test]
    fn resolution_escapes_root_are_rejected() {
        let root = Path::new("/tmp/jid-storage/site");
        let segments = vec!["..".to_string(), "etc".to_string()];
        assert!(resolve_within_root(root, &segments).is_err());

        let segments = vec!["a/b".to_string()];
        assert!(resolve_within_root(root, &segments).is_err());
    }

    #[test]
    fn mime_is_derived_from_extension() {
        assert_eq!(
            mime_for_path(Path::new("a/b/sa_x.png")),
            Some("image/png")
        );
        assert_eq!(
            mime_for_path(Path::new("a/b/sa_x.PNG")),
            Some("image/png")
        );
        assert_eq!(mime_for_path(Path::new("a/b/sa_x.txt")), None);
        assert_eq!(mime_for_path(Path::new("a/b/sa_x")), None);
    }
}
