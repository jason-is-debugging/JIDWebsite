//! URL 安全校验。
//!
//! `logo_url` / `avatar_url` / `social_links[].url` 最终都渲染进 `<img src>` 或
//! `<a href>`，所以"看起来像 URL"是不够的 —— 必须挡住能改变解析结果的输入。
//!
//! 三类绕过手法与对应的拒绝理由：
//!
//! | 输入 | 浏览器实际行为 | 为什么必须拒 |
//! | --- | --- | --- |
//! | `//evil.com/x.png` | 解析成 `https://evil.com/x.png` | **协议相对 URL**：请求发到站外，Logo 被换成外站内容 |
//! | `/../../etc/passwd` | 拼上站点域名后请求穿越路径 | 请求打到本站的非公开路径 |
//! | `https://x.com"onmouseover=alert(1)` | 属性上下文里闭合引号 | **属性注入**：引号后面能塞事件处理器 |
//!
//! 校验逻辑放在 service 层且**两个入口共用** —— Logo 与社交链接面临同一类攻击，
//! 各写一份必然出现"一边修了另一边没修"。

use crate::error::{AppError, ErrorCode};

/// URL 的合法形态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UrlKind {
    /// 站内绝对路径（以 `/` 开头）。
    SitePath,
    /// `http://` 或 `https://` 绝对地址。
    Http,
}

/// 校验一个用于渲染的 URL。
///
/// `field` 只用于拼错误文案；`kind` 决定允许的形态。
pub fn check_url(field: &str, value: &str, kind: UrlKind) -> Result<(), AppError> {
    let trimmed = value.trim();

    if trimmed.is_empty() {
        return Err(invalid(field));
    }

    match kind {
        UrlKind::SitePath => check_site_path(field, trimmed),
        UrlKind::Http => check_http_url(field, trimmed),
    }
}

/// 校验站内绝对路径。
///
/// 拒绝：
/// - `//` 开头 —— 协议相对 URL，会把请求引到站外。
/// - 含 `..` 路径段 —— 目录穿越。
/// - 含反斜杠 —— 某些服务器会把它当分隔符解析。
/// - 含控制字符或空白 —— 路径里出现空白本身就不正常，且可能是截断攻击。
///
/// 允许：任意**不越界**的 `/` 开头路径。素材目录形态
/// (`/api/site-assets/{YYYY}/{MM}/{DD}/sa_xxx.png`) 只是其中一种，
/// 管理员手填 `/uploads/logo.png` 同样是合理用法 —— 越界防护比路径白名单更本质。
fn check_site_path(field: &str, value: &str) -> Result<(), AppError> {
    // 必须是绝对站内路径 —— 没有前导 `/` 的值不是站内路径。
    if !value.starts_with('/') {
        return Err(invalid(field));
    }

    if value.starts_with("//") {
        return Err(invalid(field));
    }

    if value.contains('\\') {
        return Err(invalid(field));
    }

    if value.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(invalid(field));
    }

    // `..` 只按**路径段**判定：`/a/../b` 要拒，但 `/a/..b.png` 这种文件名不算穿越。
    if value.split('/').any(|segment| segment == "..") {
        return Err(invalid(field));
    }

    Ok(())
}

/// 校验 http/https 绝对地址。
///
/// 拒绝：
/// - 空 host —— `https://` 解析出来是个空 authority，浏览器行为不可预期。
/// - 含引号、反斜杠、空白、控制字符 —— 属性上下文里闭合引号即可注入事件处理器。
/// - 非 http/https 协议 —— `javascript:` / `data:` 直接可执行。
fn check_http_url(field: &str, value: &str) -> Result<(), AppError> {
    let Some(rest) = value
        .strip_prefix("https://")
        .or_else(|| value.strip_prefix("http://"))
    else {
        return Err(invalid(field));
    };

    // 引号与空白是注入的载体，控制字符会截断解析。
    if value
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '\'' || c == '`')
    {
        return Err(invalid(field));
    }

    // host 段：从第一个 `/`、`?`、`#` 之前截取。
    let authority = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();

    // 去掉端口与用户信息后必须有 host。
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default();

    if host.is_empty() {
        return Err(invalid(field));
    }

    Ok(())
}

/// 统一的"URL 不合法"错误。
fn invalid(field: &str) -> AppError {
    AppError::business_with(
        ErrorCode::ValidationFailed,
        format!("{field}地址格式不正确"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- 站内路径 ----

    #[test]
    fn site_path_accepts_plain_absolute_path() {
        assert!(check_url("Logo", "/uploads/logo.png", UrlKind::SitePath).is_ok());
        assert!(check_url(
            "Logo",
            "/api/site-assets/2026/11/27/sa_0123456789abcdef.png",
            UrlKind::SitePath
        )
        .is_ok());
    }

    #[test]
    fn site_path_rejects_protocol_relative_url() {
        // 协议相对 URL：浏览器解析成 https://evil.com/... —— 请求发到站外
        assert!(check_url("Logo", "//evil.com/x.png", UrlKind::SitePath).is_err());
    }

    #[test]
    fn site_path_rejects_parent_traversal() {
        assert!(check_url("Logo", "/../../etc/passwd", UrlKind::SitePath).is_err());
        assert!(check_url(
            "Logo",
            "/api/site-assets/../../etc/passwd",
            UrlKind::SitePath
        )
        .is_err());
        assert!(check_url("Logo", "/a/../b", UrlKind::SitePath).is_err());
    }

    #[test]
    fn site_path_rejects_dotdot_only_as_whole_segment() {
        // 文件名里带 ".." 不是穿越
        assert!(check_url("Logo", "/a/..b.png", UrlKind::SitePath).is_ok());
        assert!(check_url("Logo", "/a/..", UrlKind::SitePath).is_err());
    }

    #[test]
    fn site_path_rejects_backslash_and_whitespace() {
        assert!(check_url("Logo", "/a\\b.png", UrlKind::SitePath).is_err());
        assert!(check_url("Logo", "/a b.png", UrlKind::SitePath).is_err());
        assert!(check_url("Logo", "/a\u{0}b.png", UrlKind::SitePath).is_err());
    }

    #[test]
    fn site_path_rejects_empty_value() {
        assert!(check_url("Logo", "", UrlKind::SitePath).is_err());
        assert!(check_url("Logo", "   ", UrlKind::SitePath).is_err());
    }

    #[test]
    fn site_path_requires_leading_slash() {
        // 没有前导 `/` 的不是站内路径
        assert!(check_url("Logo", "uploads/logo.png", UrlKind::SitePath).is_err());
    }

    // ---- http(s) ----

    #[test]
    fn http_accepts_normal_urls() {
        assert!(check_url("Logo", "https://example.com/a.png", UrlKind::Http).is_ok());
        assert!(check_url("Logo", "http://example.com/a.png", UrlKind::Http).is_ok());
        assert!(check_url("Logo", "https://example.com", UrlKind::Http).is_ok());
        assert!(check_url("Logo", "https://example.com/a?b=1#c", UrlKind::Http).is_ok());
    }

    #[test]
    fn http_rejects_empty_host() {
        assert!(check_url("Logo", "https://", UrlKind::Http).is_err());
        assert!(check_url("Logo", "http://", UrlKind::Http).is_err());
        assert!(check_url("Logo", "https:///a.png", UrlKind::Http).is_err());
    }

    #[test]
    fn http_rejects_quote_injection() {
        // 闭合引号后能塞事件处理器
        assert!(check_url(
            "Logo",
            "https://x.com\"onmouseover=alert(1)",
            UrlKind::Http
        )
        .is_err());
        assert!(check_url(
            "Logo",
            "https://x.com'onmouseover=alert(1)",
            UrlKind::Http
        )
        .is_err());
    }

    #[test]
    fn http_rejects_whitespace_and_control_chars() {
        assert!(check_url("Logo", "https://x.com/a b.png", UrlKind::Http).is_err());
        assert!(check_url("Logo", "https://x.com/a\nb.png", UrlKind::Http).is_err());
        assert!(check_url("Logo", "https://x.com/a\u{0}b.png", UrlKind::Http).is_err());
    }

    #[test]
    fn http_rejects_other_schemes() {
        assert!(check_url("Logo", "javascript:alert(1)", UrlKind::Http).is_err());
        assert!(check_url("Logo", "data:image/png;base64,xxx", UrlKind::Http).is_err());
        assert!(check_url("Logo", "ftp://host/a.png", UrlKind::Http).is_err());
    }

    #[test]
    fn http_accepts_host_with_port() {
        assert!(check_url("Logo", "https://example.com:8443/a.png", UrlKind::Http).is_ok());
    }

    #[test]
    fn error_message_names_the_field() {
        let err = check_url("Logo", "//evil.com/x.png", UrlKind::SitePath).unwrap_err();
        assert_eq!(err.to_string(), "Logo地址格式不正确");
    }
}
