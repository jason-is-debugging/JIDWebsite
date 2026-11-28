//! 草稿与已发布版本的差异比较。
//!
//! 用于后台显示"有未发布的修改"提示。

use crate::models::{HomeSettings, SiteConfigContent, SocialLink};

/// 草稿与已发布内容是否有实质差异。
///
/// 用于后台显示"有未发布的修改"提示。
pub fn has_unpublished_changes(draft: &SiteConfigContent, published: &SiteConfigContent) -> bool {
    normalize_links(&draft.social_links) != normalize_links(&published.social_links)
        || draft.site_name != published.site_name
        || draft.logo_url != published.logo_url
        || draft.avatar_url != published.avatar_url
        || draft.slogan != published.slogan
        || draft.seo_description != published.seo_description
        || draft.footer_copyright != published.footer_copyright
        || draft.icp_number != published.icp_number
        || draft.about_md != published.about_md
        || draft.email != published.email
        || draft.home != published.home
}

/// 比较社交链接时忽略顺序与排序权重。
///
/// 只看"有哪些链接、分别是什么、启没启用"。
/// 单纯的顺序调整不算内容变化，不该触发"有未发布修改"的提示。
fn normalize_links(links: &[SocialLink]) -> Vec<(String, String, bool)> {
    let mut normalized: Vec<_> = links
        .iter()
        .map(|l| (l.name.clone(), l.url.clone(), l.enabled))
        .collect();
    normalized.sort();
    normalized
}

/// 默认的首页设置。
pub fn default_home() -> HomeSettings {
    HomeSettings::default()
}
