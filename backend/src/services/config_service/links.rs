//! 社交链接的 id 分配与字段校验。
//!
//! 契约 §2.3 定了 id 的生成与维护规则 —— 前端回传已有条目的 id 时保留，
//! 缺失或非法时由服务端重新分配。

use crate::error::{AppError, ErrorCode};
use crate::models::{SiteConfigContent, SocialLink};
use crate::services::{crypto, url_check};

/// 给社交链接分配 id。契约 §2.3 的 id 生成与维护规则。
///
/// | 前端提交的 id | 处理 |
/// | --- | --- |
/// | 格式合法且服务端已存在 | 保留（这是已有条目，身份不变） |
/// | 格式合法但服务端不存在 | 视为新条目，重新分配 |
/// | 格式不合法（前端自己造的） | 丢弃并重新生成 |
/// | 缺失 / `null` | 视为新条目，分配新 id |
///
/// 返回一份新的内容，**不修改入参** —— 入参是 handler 拿到的请求体，不该被就地改。
pub fn assign_social_link_ids(
    content: &SiteConfigContent,
    existing_ids: &[String],
) -> SiteConfigContent {
    let mut assigned = content.clone();

    assigned.social_links = content
        .social_links
        .iter()
        .map(|link| {
            let mut link = link.clone();

            let keep = link
                .id
                .as_deref()
                .filter(|id| is_valid_social_link_id(id))
                .filter(|id| existing_ids.iter().any(|e| e == id));

            link.id = Some(match keep {
                Some(id) => id.to_string(),
                None => crypto::generate_social_link_id(),
            });

            link
        })
        .collect();

    assigned
}

/// 社交链接 id 格式是否合法：`sl_` + 16 位十六进制。
pub fn is_valid_social_link_id(id: &str) -> bool {
    let Some(suffix) = id.strip_prefix("sl_") else {
        return false;
    };

    suffix.len() == 16 && suffix.chars().all(|c| c.is_ascii_hexdigit())
}

/// 校验社交链接列表。
pub fn validate_social_links(links: &[SocialLink]) -> Result<(), AppError> {
    if links.len() > 20 {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "社交链接最多 20 项",
        ));
    }

    for (idx, link) in links.iter().enumerate() {
        if validate_social_link(link).is_err() {
            let msg = format!("第 {} 个社交链接配置不正确", idx + 1);
            return Err(AppError::business_with(ErrorCode::ValidationFailed, msg));
        }
    }

    Ok(())
}

/// 校验单个社交链接。
pub fn validate_social_link(link: &SocialLink) -> Result<(), AppError> {
    let name = link.name.trim();

    if name.is_empty() || name.chars().count() > 32 {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "社交链接名称长度必须为 1~32",
        ));
    }

    if link.url.chars().count() > 512 {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "社交链接地址过长",
        ));
    }

    if let Some(icon) = &link.icon {
        if icon.chars().count() > 64 {
            return Err(AppError::business_with(
                ErrorCode::ValidationFailed,
                "社交链接图标标识过长",
            ));
        }
    }

    // email 类型允许 mailto: 或裸邮箱。
    //
    // 邮件地址单独判 —— `mailto:` 不是 URL 形态，裸邮箱更不是，
    // 但两者都不会被浏览器当成可执行协议，所以照原样放行。
    //
    // 其余类型接受 http/https 绝对地址或站内绝对路径。
    // 站内路径比外链更安全（不会把用户引到站外），但同样要挡掉
    // 协议相对 URL（`//evil.com`）与目录穿越（`/../`）。
    let url = link.url.trim();
    let valid = match link.kind {
        crate::models::SocialLinkKind::Email => url.starts_with("mailto:") || url.contains('@'),
        _ => {
            url_check::check_url("社交链接", url, url_check::UrlKind::Http).is_ok()
                || url_check::check_url("社交链接", url, url_check::UrlKind::SitePath).is_ok()
        }
    };

    if !valid {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "社交链接地址格式不正确",
        ));
    }

    Ok(())
}

/// 前台只返回启用的社交链接，按 `sort_order` 升序。
pub fn visible_links(links: &[SocialLink]) -> Vec<SocialLink> {
    let mut visible: Vec<SocialLink> = links.iter().filter(|l| l.enabled).cloned().collect();
    visible.sort_by_key(|l| l.sort_order);
    visible
}
