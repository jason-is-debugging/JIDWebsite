//! 网盘名称清洗与路径安全。
//!
//! 契约 §1.4.1（名称清洗）与数据模型文档 §1.1（磁盘布局）。
//!
//! 两条硬规则：
//!
//! - **拒绝而不是静默清洗**。静默清洗会让管理员以为自己建了 `a.txt`，
//!   实际磁盘上却是另一个名字 —— 与预期不符比报错更难排查。
//! - **路径必须落在存储根内**。网盘的路径由服务端从树结构推导，
//!   不由用户直接输入；但落盘前仍要做最后一道前缀校验。

use std::path::{Path, PathBuf};

use crate::error::{AppError, ErrorCode};

/// 存储根下的网盘子目录名。契约数据模型 §1.1。
pub const DRIVE_SUBDIR: &str = "drive";

/// 根节点名称。固定不可改。
pub const ROOT_NODE_NAME: &str = "根目录";

/// 名称长度上限（字符数，非字节数）。
pub const NAME_MAX_LEN: usize = 255;

/// 扩展名长度上限。
pub const EXTENSION_MAX_LEN: usize = 16;

/// 拒绝上传的扩展名（可执行与脚本类）。
///
/// 契约 §1.4.1 的拒绝清单。这是**本站的策略选择**，不是技术限制。
///
/// 为什么 `.html` / `.svg` 也要拒：网盘是公开可下载的，
/// 下载后在访客浏览器里双击打开就会执行脚本。
pub const REJECTED_EXTENSIONS: &[&str] = &[
    // 可执行
    "exe", "msi", "bat", "cmd", "com", "scr", "pif", "vbs", "vbe", "js", "jse", "wsf", "wsh", "ps1",
    "psm1", "sh", "bash", "zsh", "csh", "ksh", "py", "pyc", "pyo", "pl", "rb", "php", "jar", "apk",
    "dll", "so", "dyl", "elf", "bin", "run", "appimage", "deb", "rpm",
    // 脚本类（浏览器打开会执行脚本）
    "html", "htm", "svg", "xml", "xhtml",
];

/// Windows 非法字符。跨平台部署时会出问题，直接拒。
const WINDOWS_FORBIDDEN_CHARS: &[char] = &['<', '>', ':', '"', '|', '?', '*'];

/// 名称清洗的结果。
///
/// 清洗成功返回**规范化的名字**（去掉首尾空白），失败返回带字段定位的错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanName {
    /// 清洗后的名称。
    pub value: String,
    /// 小写扩展名（不含点）。无扩展名时为空串。
    pub extension: String,
}

/// 清洗文件或目录名。
///
/// 规则见契约 §1.4.1：
///
/// 1. 长度 1 ~ 255 字符
/// 2. 去首尾空白后不能为空
/// 3. 不能含路径分隔符 `/` 与 `\`
/// 4. 不能含 `..`
/// 5. 不能含控制字符与 NUL
/// 6. 不能是 `.` 或 `..`
/// 7. 不能含 `< > : " | ? *`
/// 8. 不能以空格或点结尾
/// 9. 保留扩展名
/// 10. 扩展名长度 ≤ 16 且只允许字母数字
pub fn clean_name(raw: &str, field_label: &str) -> Result<CleanName, AppError> {
    let trimmed = raw.trim();

    if trimmed.is_empty() {
        return Err(invalid_name(field_label, "名称不能为空"));
    }

    let len = trimmed.chars().count();
    if len > NAME_MAX_LEN {
        return Err(invalid_name(
            field_label,
            &format!("名称过长（最多 {NAME_MAX_LEN} 个字符）"),
        ));
    }

    if trimmed == "." || trimmed == ".." {
        return Err(invalid_name(field_label, "名称不能是 . 或 .."));
    }

    // 拒绝**路径穿越形态**的 `..`。
    //
    // 契约 §1.4.1 说"`....txt` 不是 `..`，应当接受"—— 所以判据不是
    // "含有 `..` 子串"，而是"`..` 会不会被当成一个路径段"。
    //
    // 名字在落盘时是整段作为**一个**路径段使用的（`join_path` 用 `/` 拼接，
    // 名字本身已保证不含 `/` 与 `\`）。所以只有**整个名字就是点串**时
    // 才可能被误当成路径段 —— `.` 与 `..` 已在上面单独拒掉，
    // 这里只需拒掉 `...`、`....` 这类"点得更多"的形态：
    // 它们在某些系统上会被折叠成 `..`，语义不确定。
    if is_dot_run(trimmed) {
        return Err(invalid_name(field_label, "名称不能是纯点号"));
    }

    if trimmed.contains('/') || trimmed.contains('\\') {
        return Err(invalid_name(field_label, "名称不能包含路径分隔符"));
    }

    if let Some(c) = trimmed.chars().find(|c| c.is_control()) {
        return Err(invalid_name(
            field_label,
            &format!("名称不能包含控制字符（{c:?}）"),
        ));
    }

    if let Some(c) = trimmed
        .chars()
        .find(|c| WINDOWS_FORBIDDEN_CHARS.contains(c))
    {
        return Err(invalid_name(
            field_label,
            &format!("名称不能包含字符 {c:?}"),
        ));
    }

    // Windows 会自动去掉结尾的空格与点，导致名字对不上。
    //
    // 判据分两侧：
    // - **首部**空白可以 trim 掉 —— 不会造成名字对不上。
    // - **尾部**空白必须拒绝 —— Windows 会自己删掉它，
    //   于是磁盘上是 `abc`，库里记的是 `abc `，两边对不上。
    if raw.trim_end() != raw {
        return Err(invalid_name(field_label, "名称不能以空格结尾"));
    }

    if trimmed.ends_with('.') {
        return Err(invalid_name(field_label, "名称不能以点结尾"));
    }

    let extension = extract_extension(trimmed);
    if extension.len() > EXTENSION_MAX_LEN {
        return Err(invalid_name(
            field_label,
            &format!("扩展名过长（最多 {EXTENSION_MAX_LEN} 个字符）"),
        ));
    }

    if !extension.is_empty() && !extension.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(invalid_name(field_label, "扩展名只能包含字母和数字"));
    }

    Ok(CleanName {
        value: trimmed.to_string(),
        extension,
    })
}

/// 取出小写扩展名（不含点）。
///
/// 只认**最后一个**点之后的部分，且点不能在开头 —— `.hidden` 没有扩展名。
fn extract_extension(name: &str) -> String {
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return String::new();
    };

    // 开头就是点（`.hidden`）或者点前没有内容（`a.`）都视为无扩展名。
    if stem.is_empty() || ext.is_empty() {
        return String::new();
    }

    ext.to_ascii_lowercase()
}

/// 判断一个名字是不是"全是点"。
///
/// `....` 的文件名部分是 `....` —— 全是点，不是 `..`，但同样不能作为名字：
/// 某些系统会把连续的��折叠成 `..`，语义不确定。
fn is_dot_run(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c == '.')
}

/// 判断扩展名是否在拒绝清单里。
///
/// 比较时统一小写 —— 清单里全是小写，清单外的判断也该大小写不敏感。
pub fn is_rejected_extension(extension: &str) -> bool {
    !extension.is_empty() && REJECTED_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str())
}

/// 校验文件扩展名不被拒绝。
///
/// 目录名没有扩展名的概念 —— 只在上传文件时调用。
pub fn ensure_extension_allowed(extension: &str) -> Result<(), AppError> {
    if is_rejected_extension(extension) {
        return Err(AppError::business_with(
            ErrorCode::InvalidFileName,
            "不允许上传该类型的文件",
        ));
    }

    Ok(())
}

/// 由父节点路径与名称拼出子节点路径。
///
/// 根节点的父路径是空串 —— 所以根的直接子节点路径就是 `name`，
/// 没有前导斜杠（数据模型 §2.3 规则 2）。
pub fn join_path(parent_path: &str, name: &str) -> String {
    if parent_path.is_empty() {
        name.to_string()
    } else {
        format!("{parent_path}/{name}")
    }
}

/// 把相对路径拼到存储根下，并校验最终路径仍在根内。
///
/// **这是落盘前的最后一道防线**。即使路径是由服务端推导出来的，
/// 也必须过这一关 —— 一旦推导逻辑出 bug，这里就是兜底。
///
/// 空路径指的是**根节点本身**（数据模型 §2.3 规则 2）—— 合法。
pub fn resolve_within_root(root: &Path, relative_path: &str) -> Result<PathBuf, AppError> {
    let mut path = root.to_path_buf();

    // 空路径 = 根节点，直接返回根。
    if relative_path.is_empty() {
        return Ok(path);
    }

    for segment in relative_path.split('/') {
        // 相对路径的每一段都不能是空串、`.`、`..`。
        // 空串说明路径里有 `//` 或首尾多了一个斜杠 —— 都不是合法形态。
        if segment.is_empty() || segment == "." || segment == ".." {
            return Err(out_of_root());
        }
        // 一段里不该再出现分隔符。`split('/')` 已经处理了正斜杠，
        // 这里防的是反斜杠 —— Windows 上它是分隔符，不能让它混进路径。
        if segment.contains('\\') {
            return Err(out_of_root());
        }
        path.push(segment);
    }

    if !is_within_root(root, &path) {
        return Err(out_of_root());
    }

    Ok(path)
}

/// 判断路径是否仍在存储根内。
pub fn is_within_root(root: &Path, path: &Path) -> bool {
    let root = root.components().collect::<PathBuf>();
    let path = path.components().collect::<PathBuf>();
    path.starts_with(&root)
}

/// 统一的"名称不合法"错误。
///
/// 用 `50007`（`INVALID_FILE_NAME`）而不是通用的 `10003` ——
/// 前端要区分"名字不合法"与"参数格式不对"，给的是不同的文案与处理方式。
fn invalid_name(label: &str, reason: &str) -> AppError {
    AppError::business_with(
        ErrorCode::InvalidFileName,
        format!("{label}不合法：{reason}"),
    )
}

/// 统一的"路径越界"错误。
///
/// 对外按 404 处理（不泄露路径细节），内部留日志。
fn out_of_root() -> AppError {
    tracing::warn!("路径越界，已拒绝");
    AppError::business_with(ErrorCode::ResourceNotVisible, "文件不存在")
}

#[cfg(test)]
mod tests;
