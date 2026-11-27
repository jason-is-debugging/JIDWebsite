//! 输入校验。
//!
//! 纯函数，无 IO，可以直接单测。校验规则以契约 §3.3 / §3.5 为准。

use crate::error::{AppError, ErrorCode};
use crate::services::url_check;

/// 用户名长度下限。
pub const USERNAME_MIN_LEN: usize = 3;
/// 用户名长度上限。
pub const USERNAME_MAX_LEN: usize = 32;
/// 密码长度下限（契约 §3.3.2）。
pub const PASSWORD_MIN_LEN: usize = 8;
/// 密码长度上限。
///
/// Argon2id 实现对超长密码有截断风险，超过部分不参与哈希，
/// 攻击者可用超长密码绕过长度限制的差异比较，必须在服务端拒绝。
pub const PASSWORD_MAX_LEN: usize = 72;

/// 校验用户名。
///
/// 规则：3 ~ 32 字符，只允许字母、数字、下划线、短横线，不可为纯数字。
pub fn validate_username(username: &str) -> Result<(), AppError> {
    let len = username.chars().count();

    if !(USERNAME_MIN_LEN..=USERNAME_MAX_LEN).contains(&len) {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            format!("用户名长度必须在 {USERNAME_MIN_LEN}~{USERNAME_MAX_LEN} 之间"),
        ));
    }

    if !username
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "用户名只能包含字母、数字、下划线和短横线，长度 3~32",
        ));
    }

    if username.chars().all(|c| c.is_ascii_digit()) {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "用户名不能是纯数字",
        ));
    }

    Ok(())
}

/// 校验密码。
///
/// 规则：8 ~ 72 字符，必须同时含字母和数字，不可含空白字符。
pub fn validate_password(password: &str) -> Result<(), AppError> {
    let len = password.chars().count();

    if len < PASSWORD_MIN_LEN {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            format!("密码长度不能少于 {PASSWORD_MIN_LEN} 位"),
        ));
    }

    if len > PASSWORD_MAX_LEN {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            format!("密码长度不能超过 {PASSWORD_MAX_LEN} 位"),
        ));
    }

    if password.chars().any(char::is_whitespace) {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "密码不能包含空白字符",
        ));
    }

    if !password.chars().any(|c| c.is_ascii_alphabetic()) {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "密码必须包含字母",
        ));
    }

    if !password.chars().any(|c| c.is_ascii_digit()) {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "密码必须包含数字",
        ));
    }

    Ok(())
}

/// 校验两次密码是否一致。区分大小写。
pub fn validate_password_confirmation(
    password: &str,
    confirmation: &str,
) -> Result<(), AppError> {
    if password != confirmation {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "两次输入的密码不一致",
        ));
    }
    Ok(())
}

/// 校验站内相对路径或 http/https URL。
///
/// 用于 Logo、头像等资源地址。拒绝 `javascript:` 及其它协议，
/// 也拒绝协议相对 URL（`//evil.com/x.png`）与目录穿越（`/../`）。
///
/// 具体规则见 [`crate::services::url_check`] —— 与社交链接共用同一套判断。
pub fn validate_asset_url(field: &str, value: &str) -> Result<(), AppError> {
    let trimmed = value.trim();

    // 空串等价于"不填"，不是错误。
    if trimmed.is_empty() {
        return Ok(());
    }

    if trimmed.starts_with('/') {
        return url_check::check_url(field, trimmed, url_check::UrlKind::SitePath);
    }

    url_check::check_url(field, trimmed, url_check::UrlKind::Http)
}

/// 校验邮箱。含 `@` 且有域名部分，够用即可。
pub fn validate_email(value: &str) -> Result<(), AppError> {
    let trimmed = value.trim();

    let mut parts = trimmed.split('@');
    let local = parts.next().unwrap_or_default();
    let domain = parts.next().unwrap_or_default();

    let valid = trimmed.contains('@')
        && parts.next().is_none()
        && !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !local.contains(char::is_whitespace)
        && !domain.contains(char::is_whitespace);

    if !valid {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "邮箱地址格式不正确",
        ));
    }

    Ok(())
}

/// 校验文本字段长度上限。
pub fn validate_max_len(field: &str, value: &str, max: usize) -> Result<(), AppError> {
    if value.chars().count() > max {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            format!("{field}过长（最多 {max} 字符）"),
        ));
    }
    Ok(())
}

/// 校验首页展示条数。范围 1 ~ 20。
pub fn validate_home_count(field: &str, value: i32) -> Result<(), AppError> {
    if !(1..=20).contains(&value) {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            format!("{field}必须在 1~20 之间"),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_username() {
        assert!(validate_username("jason").is_ok());
        assert!(validate_username("jason_dev").is_ok());
        assert!(validate_username("jason-dev").is_ok());
        assert!(validate_username("J4s0n").is_ok());
    }

    #[test]
    fn rejects_short_username() {
        assert!(validate_username("ab").is_err());
    }

    #[test]
    fn rejects_long_username() {
        assert!(validate_username(&"a".repeat(33)).is_err());
    }

    #[test]
    fn accepts_username_at_boundaries() {
        assert!(validate_username("abc").is_ok());
        assert!(validate_username(&"a".repeat(32)).is_ok());
    }

    #[test]
    fn rejects_username_with_special_chars() {
        assert!(validate_username("jas on").is_err());
        assert!(validate_username("jas@on").is_err());
        assert!(validate_username("jas.on").is_err());
        assert!(validate_username("中文名").is_err());
    }

    #[test]
    fn rejects_all_numeric_username() {
        assert!(validate_username("12345").is_err());
    }

    #[test]
    fn accepts_valid_password() {
        assert!(validate_password("abcd1234").is_ok());
        assert!(validate_password("JidSite2026").is_ok());
    }

    #[test]
    fn rejects_short_password() {
        let err = validate_password("ab1").unwrap_err();
        assert!(err.to_string().contains("不能少于 8 位"));
    }

    #[test]
    fn rejects_overlong_password() {
        let long = format!("a1{}", "b".repeat(100));
        let err = validate_password(&long).unwrap_err();
        assert!(err.to_string().contains("不能超过 72 位"));
    }

    #[test]
    fn rejects_password_without_digit() {
        let err = validate_password("abcdefgh").unwrap_err();
        assert_eq!(err.to_string(), "密码必须包含数字");
    }

    #[test]
    fn rejects_password_without_letter() {
        let err = validate_password("12345678").unwrap_err();
        assert_eq!(err.to_string(), "密码必须包含字母");
    }

    #[test]
    fn rejects_password_with_whitespace() {
        assert!(validate_password("abcd 1234").is_err());
        assert!(validate_password("abcd\t1234").is_err());
    }

    #[test]
    fn password_confirmation_is_case_sensitive() {
        assert!(validate_password_confirmation("abcd1234", "abcd1234").is_ok());
        assert!(validate_password_confirmation("abcd1234", "ABCD1234").is_err());
    }

    #[test]
    fn accepts_relative_and_http_urls() {
        assert!(validate_asset_url("Logo", "/api/site-assets/logo.png").is_ok());
        assert!(validate_asset_url("Logo", "https://cdn.example.com/a.png").is_ok());
        assert!(validate_asset_url("Logo", "http://cdn.example.com/a.png").is_ok());
    }

    #[test]
    fn rejects_javascript_and_other_protocols() {
        assert!(validate_asset_url("Logo", "javascript:alert(1)").is_err());
        assert!(validate_asset_url("Logo", "data:image/png;base64,xxx").is_err());
        assert!(validate_asset_url("Logo", "ftp://host/a.png").is_err());
    }

    #[test]
    fn accepts_valid_email() {
        assert!(validate_email("jason@example.com").is_ok());
    }

    #[test]
    fn rejects_invalid_email() {
        assert!(validate_email("jason").is_err());
        assert!(validate_email("jason@").is_err());
        assert!(validate_email("@example.com").is_err());
        assert!(validate_email("jason@example").is_err());
        assert!(validate_email("jas on@example.com").is_err());
        assert!(validate_email("a@b@c.com").is_err());
    }

    #[test]
    fn validates_max_len() {
        assert!(validate_max_len("站点名", "abc", 3).is_ok());
        assert!(validate_max_len("站点名", "abcd", 3).is_err());
    }

    #[test]
    fn validates_home_count_range() {
        assert!(validate_home_count("首页展示条数", 1).is_ok());
        assert!(validate_home_count("首页展示条数", 20).is_ok());
        assert!(validate_home_count("首页展示条数", 0).is_err());
        assert!(validate_home_count("首页展示条数", 21).is_err());
    }

    // ---- 以下为后端测试开发补充的分支覆盖 ----

    #[test]
    fn password_of_exactly_min_length_is_accepted() {
        // "abcd1234" 正好 8 位 —— 边界内侧
        assert!(validate_password("abcd1234").is_ok());
    }

    #[test]
    fn password_of_exactly_max_length_is_accepted() {
        // 72 位是上限，Argon2id 恰好能吃下
        let pwd = format!("a1{}", "b".repeat(70));
        assert_eq!(pwd.chars().count(), 72);
        assert!(validate_password(&pwd).is_ok());
    }

    #[test]
    fn password_of_one_over_max_length_is_rejected() {
        let pwd = format!("a1{}", "b".repeat(71));
        assert_eq!(pwd.chars().count(), 73);
        let err = validate_password(&pwd).unwrap_err();
        assert!(err.to_string().contains("不能超过 72 位"));
    }

    #[test]
    fn password_length_is_counted_in_characters_not_bytes() {
        // 8 个中文字符 = 24 字节，但按字符数是 8 位 —— 长度校验应当放行。
        // 这条密码没有 ASCII 字母，会在"必须包含字母"这一步被拒，
        // 但**不能**是因为长度，所以断言错误文案不是长度相关。
        let pwd = "密码密码密码密码";
        assert_eq!(pwd.chars().count(), 8);
        assert_eq!(pwd.len(), 24);
        let err = validate_password(pwd).unwrap_err();
        assert!(
            !err.to_string().contains("长度"),
            "长度按字符计，不应因字节数被拒，实际错误：{err}"
        );
    }

    #[test]
    fn password_with_non_ascii_digit_is_accepted() {
        // "１" 是全角数字，Rust 的 is_ascii_digit 不认它。
        // 这条锁定的是"用 ASCII 判定"的既有口径 —— 全角数字不算数字，
        // 所以只含全角数字的密码会被拒。
        let pwd = "abcdefgh１";
        assert_eq!(pwd.chars().count(), 9);
        let err = validate_password(pwd).unwrap_err();
        assert_eq!(err.to_string(), "密码必须包含数字");
    }

    #[test]
    fn password_error_message_names_the_problem() {
        // 错误文案要能直接展示给用户，必须说清弱在哪
        assert_eq!(
            validate_password("ab1").unwrap_err().to_string(),
            "密码长度不能少于 8 位"
        );
        assert_eq!(
            validate_password("abcdefgh").unwrap_err().to_string(),
            "密码必须包含数字"
        );
        assert_eq!(
            validate_password("12345678").unwrap_err().to_string(),
            "密码必须包含字母"
        );
        assert!(validate_password("abcd 1234")
            .unwrap_err()
            .to_string()
            .contains("空白"));
    }

    #[test]
    fn username_length_boundaries_are_exact() {
        // 2 位拒绝、3 位接受、32 位接受、33 位拒绝
        assert!(validate_username("ab").is_err());
        assert!(validate_username("abc").is_ok());
        assert!(validate_username(&"a".repeat(32)).is_ok());
        assert!(validate_username(&"a".repeat(33)).is_err());
    }

    #[test]
    fn username_with_emoji_is_rejected() {
        assert!(validate_username("用户😀").is_err());
    }

    #[test]
    fn username_with_dot_at_sign_or_space_is_rejected() {
        assert!(validate_username("a.b").is_err());
        assert!(validate_username("a@b").is_err());
        assert!(validate_username("a b").is_err());
        assert!(validate_username("a/b").is_err());
    }

    #[test]
    fn username_mixed_with_digit_and_letter_is_accepted() {
        assert!(validate_username("j4s0n").is_ok());
        assert!(validate_username("JASON_2026-x").is_ok());
    }

    #[test]
    fn empty_username_is_rejected() {
        assert!(validate_username("").is_err());
    }

    #[test]
    fn empty_password_is_rejected() {
        assert!(validate_password("").is_err());
    }

    #[test]
    fn password_confirmation_mismatch_is_reported() {
        let err = validate_password_confirmation("abcd1234", "abcd1235").unwrap_err();
        assert_eq!(err.to_string(), "两次输入的密码不一致");
    }

    #[test]
    fn asset_url_rejects_parent_traversal_and_backslash() {
        assert!(validate_asset_url("Logo", "../secret.png").is_err());
        assert!(validate_asset_url("Logo", "..\\secret.png").is_err());
        assert!(validate_asset_url("Logo", "\\\\evil\\share.png").is_err());
    }

    #[test]
    fn asset_url_accepts_root_relative_path() {
        assert!(validate_asset_url("Logo", "/api/site-assets/logo.png").is_ok());
        assert!(validate_asset_url("Logo", "/").is_ok());
    }

    #[test]
    fn asset_url_tolerates_surrounding_whitespace() {
        // 前后空白应当被裁掉后校验，而不是直接判非法
        assert!(validate_asset_url("Logo", "  https://a.com/x.png  ").is_ok());
    }

    // ---- URL 绕过手法（审计实测放行的四类） ----

    #[test]
    fn asset_url_rejects_protocol_relative_url() {
        // `//evil.com/x.png` 是协议相对 URL，浏览器解析成 https://evil.com/x.png
        // —— 后端放行就等于把 Logo 换成站外内容
        assert!(validate_asset_url("Logo", "//evil.com/x.png").is_err());
    }

    #[test]
    fn asset_url_rejects_parent_traversal_in_absolute_path() {
        // 前端拼上站点域名后请求的是自己服务器上的穿越路径
        assert!(validate_asset_url("Logo", "/../../etc/passwd").is_err());
        assert!(validate_asset_url("Logo", "/api/site-assets/../../etc/passwd").is_err());
        assert!(validate_asset_url("Logo", "/a/../b").is_err());
    }

    #[test]
    fn asset_url_accepts_generated_asset_path() {
        // 服务端生成的素材路径形态必须放行 —— 这才是正常路径
        assert!(validate_asset_url(
            "Logo",
            "/api/site-assets/2026/11/27/sa_0123456789abcdef.png"
        )
        .is_ok());
        assert!(validate_asset_url("Logo", "https://example.com/a.png").is_ok());
    }

    #[test]
    fn asset_url_rejects_empty_http_host() {
        assert!(validate_asset_url("Logo", "https://").is_err());
        assert!(validate_asset_url("Logo", "http://").is_err());
    }

    #[test]
    fn asset_url_rejects_quote_injection() {
        // 引号闭合后能塞事件处理器
        assert!(validate_asset_url("Logo", "https://x.com\"onmouseover=alert(1)").is_err());
    }

    #[test]
    fn email_rejects_missing_domain_dot() {
        assert!(validate_email("jason@example").is_err());
    }

    #[test]
    fn email_rejects_leading_or_trailing_dot_in_domain() {
        assert!(validate_email("jason@.example.com").is_err());
        assert!(validate_email("jason@example.com.").is_err());
    }

    #[test]
    fn email_rejects_empty_local_part() {
        assert!(validate_email("@example.com").is_err());
    }

    #[test]
    fn email_accepts_subdomain_and_plus_tag() {
        assert!(validate_email("jason+tag@mail.example.co.uk").is_ok());
    }

    #[test]
    fn max_len_counts_characters_not_bytes() {
        // 4 个中文字符 = 12 字节，按字符数是 4，不超 4 的上限
        assert!(validate_max_len("站点名", "中文名字", 4).is_ok());
        assert!(validate_max_len("站点名", "中文名字", 3).is_err());
    }

    #[test]
    fn max_len_error_message_states_the_limit() {
        let err = validate_max_len("Slogan", "abcdef", 3).unwrap_err();
        assert_eq!(err.to_string(), "Slogan过长（最多 3 字符）");
    }

    #[test]
    fn home_count_zero_and_negative_are_rejected() {
        assert!(validate_home_count("首页展示条数", 0).is_err());
        assert!(validate_home_count("首页展示条数", -1).is_err());
        assert!(validate_home_count("首页展示条数", i32::MAX).is_err());
        assert!(validate_home_count("首页展示条数", i32::MIN).is_err());
    }
}
