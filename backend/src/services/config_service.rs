//! 站点配置服务。
//!
//! 草稿 / 发布双版本：前台读 `published`，后台编辑 `draft`。
//! 发布 = 插入一条新的 published 行，旧版本保留为历史。

use chrono::Utc;
use sqlx::AnyPool;

use crate::error::{AppError, ErrorCode};
use crate::models::{
    ConfigStatus, HomeSettings, SiteConfig, SiteConfigContent, SocialLink,
};
use crate::repositories::sqlx_impl::SqlxSiteConfigRepository;
use crate::repositories::SiteConfigRepository;
use crate::services::validation;

/// 站点配置业务。
#[derive(Clone)]
pub struct SiteConfigService {
    pool: AnyPool,
}

impl SiteConfigService {
    pub fn new(pool: AnyPool) -> Self {
        Self { pool }
    }

    /// 读已发布配置（前台用）。
    ///
    /// 没发布过返回 `10003` + 404 —— 这是全新部署的正常状态，不是故障。
    pub async fn published(&self) -> Result<SiteConfig, AppError> {
        let repo = SqlxSiteConfigRepository::new(self.pool.clone());
        repo.get_published().await?.ok_or_else(|| {
            AppError::business_with(ErrorCode::ResourceNotVisible, "站点配置尚未发布")
        })
    }

    /// 读草稿配置（后台用）。
    ///
    /// 草稿不存在时返回基于已发布版本派生的内容，**不落库**。
    pub async fn draft(&self) -> Result<SiteConfig, AppError> {
        let repo = SqlxSiteConfigRepository::new(self.pool.clone());

        if let Some(draft) = repo.get_draft().await? {
            return Ok(draft);
        }

        let published = repo.get_published().await?.ok_or_else(|| {
            AppError::business_with(ErrorCode::ResourceNotVisible, "站点配置尚未发布")
        })?;

        // 派生一份草稿，不写库 —— 直到前端第一次保存才创建草稿行。
        let now = Utc::now();
        Ok(SiteConfig {
            id: published.id,
            status: ConfigStatus::Draft,
            version: published.version,
            content: published.content,
            published_at: None,
            created_at: now,
            updated_at: now,
        })
    }

    /// 判断草稿是独立编辑的还是从已发布版本派生的。
    ///
    /// 草稿行存在 = 独立编辑（`draft`）；不存在 = 派生（`published`）。
    pub async fn draft_source(&self) -> Result<&'static str, AppError> {
        let repo = SqlxSiteConfigRepository::new(self.pool.clone());
        if repo.get_draft().await?.is_some() {
            Ok("draft")
        } else {
            Ok("published")
        }
    }

    /// 保存草稿。整表覆盖，PUT 语义。
    pub async fn save_draft(&self, content: &SiteConfigContent) -> Result<SiteConfig, AppError> {
        validate_content(content)?;

        let repo = SqlxSiteConfigRepository::new(self.pool.clone());
        repo.save_draft(content).await
    }

    /// 发布草稿。
    pub async fn publish(&self) -> Result<SiteConfig, AppError> {
        let repo = SqlxSiteConfigRepository::new(self.pool.clone());

        let draft = match repo.get_draft().await? {
            Some(d) => d,
            None => {
                // 没有草稿：基于已发布版本派生一份再发布。
                let published = repo.get_published().await?.ok_or_else(|| {
                    AppError::business_with(ErrorCode::ResourceNotVisible, "站点配置尚未发布")
                })?;
                published
            }
        };

        // 发布前再校验一次，草稿可能被绕过 service 层直接改过。
        validate_content(&draft.content)?;

        repo.publish_draft().await
    }

    /// 放弃草稿，回到已发布版本。
    pub async fn reset_draft(&self) -> Result<SiteConfig, AppError> {
        let repo = SqlxSiteConfigRepository::new(self.pool.clone());

        // 先确认有已发布版本可回退。
        if repo.get_published().await?.is_none() {
            return Err(AppError::business_with(
                ErrorCode::ResourceNotVisible,
                "站点配置尚未发布",
            ));
        }

        repo.delete_draft().await?;
        self.draft().await
    }
}

/// 校验站点配置内容。
pub fn validate_content(content: &SiteConfigContent) -> Result<(), AppError> {
    let site_name = content.site_name.trim();

    if site_name.is_empty() {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "站点名不能为空",
        ));
    }
    validation::validate_max_len("站点名", site_name, 64)?;

    if let Some(v) = &content.logo_url {
        validation::validate_max_len("Logo", v, 512)?;
        validation::validate_asset_url("Logo", v)?;
    }

    if let Some(v) = &content.avatar_url {
        validation::validate_max_len("头像", v, 512)?;
        validation::validate_asset_url("头像", v)?;
    }

    if let Some(v) = &content.slogan {
        // 上限 60，与界面计数器一致（契约 §1.9）
        validation::validate_max_len("Slogan", v, 60)?;
    }

    if let Some(v) = &content.seo_description {
        // 上限 160，与界面计数器一致（契约 §1.9）
        validation::validate_max_len("SEO 描述", v, 160)?;
    }

    if let Some(v) = &content.footer_copyright {
        validation::validate_max_len("页脚版权", v, 200)?;
    }

    if let Some(v) = &content.icp_number {
        validation::validate_max_len("备案号", v, 64)?;
    }

    if let Some(v) = &content.about_md {
        validation::validate_max_len("关于页正文", v, 100_000)?;
    }

    if let Some(v) = &content.email {
        // 空串等价于"不填"（前端表单清空后提交空串），不该当成格式错误。
        if !v.trim().is_empty() {
            validation::validate_max_len("邮箱", v, 128)?;
            validation::validate_email(v)?;
        }
    }

    validate_social_links(&content.social_links)?;

    validation::validate_home_count("首页展示条数", content.home.blog_count)?;
    validation::validate_home_count("首页展示条数", content.home.drive_count)?;

    Ok(())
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

    // email 类型允许 mailto: 或裸邮箱，其余必须是 http/https。
    let url = link.url.trim();
    let valid = match link.kind {
        crate::models::SocialLinkKind::Email => {
            url.starts_with("mailto:") || url.contains('@')
        }
        _ => url.starts_with("http://") || url.starts_with("https://"),
    };

    if !valid {
        return Err(AppError::business_with(
            ErrorCode::ValidationFailed,
            "社交链接地址格式不正确",
        ));
    }

    Ok(())
}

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

/// 前台只返回启用的社交链接，按 `sort_order` 升序。
pub fn visible_links(links: &[SocialLink]) -> Vec<SocialLink> {
    let mut visible: Vec<SocialLink> = links.iter().filter(|l| l.enabled).cloned().collect();
    visible.sort_by_key(|l| l.sort_order);
    visible
}

/// 默认的首页设置。
pub fn default_home() -> HomeSettings {
    HomeSettings::default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::SocialLinkKind;

    fn link(name: &str, kind: SocialLinkKind, url: &str) -> SocialLink {
        SocialLink {
            name: name.to_string(),
            kind,
            url: url.to_string(),
            icon: None,
            enabled: true,
            sort_order: 0,
        }
    }

    #[test]
    fn rejects_empty_site_name() {
        let content = SiteConfigContent {
            site_name: "   ".to_string(),
            ..Default::default()
        };
        let err = validate_content(&content).unwrap_err();
        assert_eq!(err.to_string(), "站点名不能为空");
    }

    #[test]
    fn accepts_minimal_valid_content() {
        let content = SiteConfigContent {
            site_name: "JID's Space".to_string(),
            ..Default::default()
        };
        assert!(validate_content(&content).is_ok());
    }

    #[test]
    fn rejects_bad_logo_url() {
        let content = SiteConfigContent {
            site_name: "JID".to_string(),
            logo_url: Some("javascript:alert(1)".to_string()),
            ..Default::default()
        };
        let err = validate_content(&content).unwrap_err();
        assert!(err.to_string().contains("Logo"));
    }

    #[test]
    fn rejects_bad_email() {
        let content = SiteConfigContent {
            site_name: "JID".to_string(),
            email: Some("not-an-email".to_string()),
            ..Default::default()
        };
        let err = validate_content(&content).unwrap_err();
        assert_eq!(err.to_string(), "邮箱地址格式不正确");
    }

    #[test]
    fn rejects_home_count_out_of_range() {
        let content = SiteConfigContent {
            site_name: "JID".to_string(),
            home: HomeSettings {
                show_blog: true,
                show_drive: true,
                blog_count: 0,
                drive_count: 5,
            },
            ..Default::default()
        };
        let err = validate_content(&content).unwrap_err();
        assert!(err.to_string().contains("1~20"));
    }

    #[test]
    fn rejects_too_many_social_links() {
        let links: Vec<SocialLink> = (0..21)
            .map(|i| link(&format!("L{i}"), SocialLinkKind::Github, "https://github.com/j"))
            .collect();
        let err = validate_social_links(&links).unwrap_err();
        assert!(err.to_string().contains("最多 20 项"));
    }

    #[test]
    fn reports_which_social_link_is_invalid() {
        let links = vec![
            link("GitHub", SocialLinkKind::Github, "https://github.com/j"),
            link("Bad", SocialLinkKind::Github, "javascript:alert(1)"),
        ];
        let err = validate_social_links(&links).unwrap_err();
        assert_eq!(err.to_string(), "第 2 个社交链接配置不正确");
    }

    #[test]
    fn email_kind_accepts_mailto() {
        let links = vec![link("邮箱", SocialLinkKind::Email, "mailto:j@example.com")];
        assert!(validate_social_links(&links).is_ok());
    }

    #[test]
    fn email_kind_accepts_bare_email() {
        let links = vec![link("邮箱", SocialLinkKind::Email, "j@example.com")];
        assert!(validate_social_links(&links).is_ok());
    }

    #[test]
    fn non_email_kind_rejects_mailto() {
        let links = vec![link("GitHub", SocialLinkKind::Github, "mailto:j@example.com")];
        assert!(validate_social_links(&links).is_err());
    }

    #[test]
    fn visible_links_filters_disabled_and_sorts() {
        let links = vec![
            SocialLink {
                sort_order: 2,
                enabled: true,
                ..link("B", SocialLinkKind::Github, "https://b.com")
            },
            SocialLink {
                sort_order: 1,
                enabled: false,
                ..link("Hidden", SocialLinkKind::Github, "https://h.com")
            },
            SocialLink {
                sort_order: 0,
                enabled: true,
                ..link("A", SocialLinkKind::Github, "https://a.com")
            },
        ];
        let visible = visible_links(&links);
        assert_eq!(visible.len(), 2);
        assert_eq!(visible[0].name, "A");
        assert_eq!(visible[1].name, "B");
    }

    #[test]
    fn detects_unpublished_changes() {
        let published = SiteConfigContent {
            site_name: "JID".to_string(),
            ..Default::default()
        };
        let mut draft = published.clone();
        assert!(!has_unpublished_changes(&draft, &published));

        draft.slogan = Some("新的".to_string());
        assert!(has_unpublished_changes(&draft, &published));
    }

    #[test]
    fn social_link_order_does_not_count_as_change() {
        let a = link("A", SocialLinkKind::Github, "https://a.com");
        let mut b = a.clone();
        b.sort_order = 99;
        let mut links_a = vec![a];
        let links_b = vec![b];
        links_a[0].sort_order = 1;

        let published = SiteConfigContent {
            social_links: links_a,
            ..Default::default()
        };
        let draft = SiteConfigContent {
            social_links: links_b,
            ..Default::default()
        };
        assert!(!has_unpublished_changes(&draft, &published));
    }

    // ---- 以下为后端测试开发补充的分支覆盖 ----

    #[test]
    fn slogan_of_exactly_60_chars_is_accepted() {
        // 契约 §1.9：slogan 上限 60，与界面计数器一致
        let content = SiteConfigContent {
            site_name: "JID".to_string(),
            slogan: Some("あ".repeat(60)),
            ..Default::default()
        };
        assert!(validate_content(&content).is_ok());
    }

    #[test]
    fn slogan_of_61_chars_is_rejected() {
        // 契约 §1.9 收紧到 60，实现里目前还是 200 —— 这条测试锁住契约口径
        let content = SiteConfigContent {
            site_name: "JID".to_string(),
            slogan: Some("あ".repeat(61)),
            ..Default::default()
        };
        let err = validate_content(&content).unwrap_err();
        assert!(
            err.to_string().contains("最多 60 字符"),
            "期望 Slogan 上限为 60，实际错误：{}",
            err.to_string()
        );
    }

    #[test]
    fn seo_description_of_exactly_160_chars_is_accepted() {
        // 契约 §1.9：seo_description 上限 160
        let content = SiteConfigContent {
            site_name: "JID".to_string(),
            seo_description: Some("あ".repeat(160)),
            ..Default::default()
        };
        assert!(validate_content(&content).is_ok());
    }

    #[test]
    fn seo_description_of_161_chars_is_rejected() {
        let content = SiteConfigContent {
            site_name: "JID".to_string(),
            seo_description: Some("あ".repeat(161)),
            ..Default::default()
        };
        let err = validate_content(&content).unwrap_err();
        assert!(
            err.to_string().contains("最多 160 字符"),
            "期望 SEO 描述上限为 160，实际错误：{}",
            err.to_string()
        );
    }

    #[test]
    fn site_name_of_exactly_64_chars_is_accepted() {
        let content = SiteConfigContent {
            site_name: "あ".repeat(64),
            ..Default::default()
        };
        assert!(validate_content(&content).is_ok());
    }

    #[test]
    fn site_name_of_65_chars_is_rejected() {
        let content = SiteConfigContent {
            site_name: "あ".repeat(65),
            ..Default::default()
        };
        let err = validate_content(&content).unwrap_err();
        assert!(err.to_string().contains("站点名"));
    }

    #[test]
    fn site_name_of_only_whitespace_is_rejected() {
        for name in ["", " ", "\t", "\n", "   \t\n  "] {
            let content = SiteConfigContent {
                site_name: name.to_string(),
                ..Default::default()
            };
            assert_eq!(
                validate_content(&content).unwrap_err().to_string(),
                "站点名不能为空"
            );
        }
    }

    #[test]
    fn about_md_of_exactly_100000_chars_is_accepted() {
        let content = SiteConfigContent {
            site_name: "JID".to_string(),
            about_md: Some("あ".repeat(100_000)),
            ..Default::default()
        };
        assert!(validate_content(&content).is_ok());
    }

    #[test]
    fn about_md_of_100001_chars_is_rejected() {
        let content = SiteConfigContent {
            site_name: "JID".to_string(),
            about_md: Some("あ".repeat(100_001)),
            ..Default::default()
        };
        let err = validate_content(&content).unwrap_err();
        assert!(err.to_string().contains("100000"));
    }

    #[test]
    fn empty_social_links_list_is_accepted() {
        let content = SiteConfigContent {
            site_name: "JID".to_string(),
            social_links: Vec::new(),
            ..Default::default()
        };
        assert!(validate_content(&content).is_ok());
    }

    #[test]
    fn exactly_20_social_links_are_accepted() {
        let links: Vec<SocialLink> = (0..20)
            .map(|i| link(&format!("L{i}"), SocialLinkKind::Github, "https://github.com/j"))
            .collect();
        let content = SiteConfigContent {
            site_name: "JID".to_string(),
            social_links: links,
            ..Default::default()
        };
        assert!(validate_content(&content).is_ok());
    }

    #[test]
    fn social_link_with_blank_name_is_rejected() {
        let links = vec![link("   ", SocialLinkKind::Github, "https://github.com/j")];
        let err = validate_social_links(&links).unwrap_err();
        assert!(err.to_string().contains("第 1 个"));
    }

    #[test]
    fn social_link_with_33_char_name_is_rejected() {
        let links = vec![link(&"n".repeat(33), SocialLinkKind::Github, "https://github.com/j")];
        assert!(validate_social_links(&links).is_err());
    }

    #[test]
    fn social_link_with_32_char_name_is_accepted() {
        let links = vec![link(&"n".repeat(32), SocialLinkKind::Github, "https://github.com/j")];
        assert!(validate_social_links(&links).is_ok());
    }

    #[test]
    fn social_link_url_of_513_chars_is_rejected() {
        // 512 是上限，513 应当被拒
        let long = format!("https://github.com/{}", "a".repeat(494));
        assert_eq!(long.chars().count(), 513);
        let links = vec![link("GitHub", SocialLinkKind::Github, &long)];
        assert!(validate_social_links(&links).is_err());
    }

    #[test]
    fn social_link_url_of_512_chars_is_accepted() {
        let long = format!("https://github.com/{}", "a".repeat(493));
        assert_eq!(long.chars().count(), 512);
        let links = vec![link("GitHub", SocialLinkKind::Github, &long)];
        assert!(validate_social_links(&links).is_ok());
    }

    #[test]
    fn social_link_icon_of_65_chars_is_rejected() {
        let mut l = link("GitHub", SocialLinkKind::Github, "https://github.com/j");
        l.icon = Some("i".repeat(65));
        assert!(validate_social_links(&[l]).is_err());
    }

    #[test]
    fn social_link_icon_of_64_chars_is_accepted() {
        let mut l = link("GitHub", SocialLinkKind::Github, "https://github.com/j");
        l.icon = Some("i".repeat(64));
        assert!(validate_social_links(&[l]).is_ok());
    }

    #[test]
    fn social_link_with_null_icon_is_accepted() {
        let mut l = link("GitHub", SocialLinkKind::Github, "https://github.com/j");
        l.icon = None;
        assert!(validate_social_links(&[l]).is_ok());
    }

    #[test]
    fn visible_links_keeps_disabled_item_out_entirely() {
        let links = vec![
            SocialLink {
                enabled: true,
                sort_order: 1,
                ..link("A", SocialLinkKind::Github, "https://a.com")
            },
            SocialLink {
                enabled: false,
                sort_order: 0,
                ..link("B", SocialLinkKind::Github, "https://b.com")
            },
        ];
        let visible = visible_links(&links);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].name, "A");
    }

    #[test]
    fn visible_links_on_empty_list_returns_empty() {
        assert!(visible_links(&[]).is_empty());
    }

    #[test]
    fn visible_links_with_equal_sort_order_keeps_stable_relative_order() {
        let links = vec![
            SocialLink {
                sort_order: 1,
                ..link("A", SocialLinkKind::Github, "https://a.com")
            },
            SocialLink {
                sort_order: 1,
                ..link("B", SocialLinkKind::Github, "https://b.com")
            },
        ];
        let visible = visible_links(&links);
        assert_eq!(visible.len(), 2);
        assert_eq!(visible[0].name, "A");
        assert_eq!(visible[1].name, "B");
    }

    #[test]
    fn home_count_is_still_validated_when_section_is_hidden() {
        // 契约 §3.5.3：show_* 为 false 时 blog_count 仍需合法（存但不生效）
        let content = SiteConfigContent {
            site_name: "JID".to_string(),
            home: HomeSettings {
                show_blog: false,
                show_drive: false,
                blog_count: 99,
                drive_count: 5,
            },
            ..Default::default()
        };
        assert!(validate_content(&content).is_err());
    }

    #[test]
    fn drive_count_out_of_range_is_rejected() {
        let content = SiteConfigContent {
            site_name: "JID".to_string(),
            home: HomeSettings {
                show_blog: true,
                show_drive: true,
                blog_count: 5,
                drive_count: 0,
            },
            ..Default::default()
        };
        assert!(validate_content(&content).is_err());
    }

    #[test]
    fn empty_email_is_accepted_as_null_equivalent() {
        // 空串等价于"不填"，不该被当成格式错误
        let content = SiteConfigContent {
            site_name: "JID".to_string(),
            email: Some(String::new()),
            ..Default::default()
        };
        assert!(validate_content(&content).is_ok());
    }

    #[test]
    fn unpublished_changes_are_detected_for_each_field() {
        let base = SiteConfigContent {
            site_name: "JID".to_string(),
            ..Default::default()
        };

        let mut draft = base.clone();
        draft.logo_url = Some("/x.png".to_string());
        assert!(has_unpublished_changes(&draft, &base));

        let mut draft = base.clone();
        draft.email = Some("a@b.com".to_string());
        assert!(has_unpublished_changes(&draft, &base));

        let mut draft = base.clone();
        draft.home.blog_count = 6;
        assert!(has_unpublished_changes(&draft, &base));
    }

    #[test]
    fn toggling_link_enabled_counts_as_change() {
        let mut enabled = link("A", SocialLinkKind::Github, "https://a.com");
        enabled.enabled = true;
        let mut disabled = enabled.clone();
        disabled.enabled = false;

        let published = SiteConfigContent {
            social_links: vec![enabled],
            ..Default::default()
        };
        let draft = SiteConfigContent {
            social_links: vec![disabled],
            ..Default::default()
        };
        assert!(has_unpublished_changes(&draft, &published));
    }
}
