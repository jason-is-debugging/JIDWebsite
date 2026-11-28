//! 站点配置服务。
//!
//! 草稿 / 发布双版本：前台读 `published`，后台编辑 `draft`。
//! 发布 = 插入一条新的 published 行，旧版本保留为历史。

use chrono::Utc;
use sqlx::SqlitePool;

use crate::error::{AppError, ErrorCode};
use crate::models::{ConfigStatus, HomeSettings, SiteConfig, SiteConfigContent, SocialLink};
use crate::repositories::sqlx::SqlxSiteConfigRepository;
use crate::repositories::SiteConfigRepository;
use crate::services::{crypto, drive::DriveService, drive_logo, url_check, validation};

/// 站点配置业务。
#[derive(Clone)]
pub struct SiteConfigService {
    pool: SqlitePool,
    /// 网盘服务 —— 解析 Logo / 头像的网盘节点引用时要用。
    drive: DriveService,
}

impl SiteConfigService {
    pub fn new(pool: SqlitePool, drive: DriveService) -> Self {
        Self { pool, drive }
    }

    /// 读已发布配置（前台用）。
    ///
    /// 没发布过返回 `10003` + 404 —— 这是全新部署的正常状态，不是故障。
    ///
    /// `logo_url` / `avatar_url` 是**计算值**（数据模型 §5.2）——
    /// 有 `*_node_id` 时按优先级解析成网盘文件地址。
    pub async fn published(&self) -> Result<SiteConfig, AppError> {
        let repo = SqlxSiteConfigRepository::new(self.pool.clone());
        let mut config = repo.get_published().await?.ok_or_else(|| {
            AppError::business_with(ErrorCode::ResourceNotVisible, "站点配置尚未发布")
        })?;

        let (logo, avatar) = self.resolve_asset_urls(&config.content).await?;
        config.content.logo_url = logo;
        config.content.avatar_url = avatar;

        Ok(config)
    }

    /// 读草稿配置（后台用）。
    ///
    /// 草稿不存在时返回基于已发布版本派生的内容，**不落库**。
    pub async fn draft(&self) -> Result<SiteConfig, AppError> {
        let repo = SqlxSiteConfigRepository::new(self.pool.clone());

        let mut draft = match repo.get_draft().await? {
            Some(d) => d,
            None => {
                let published = repo.get_published().await?.ok_or_else(|| {
                    AppError::business_with(ErrorCode::ResourceNotVisible, "站点配置尚未发布")
                })?;

                // 派生一份草稿，不写库 —— 直到前端第一次保存才创建草稿行。
                let now = Utc::now();
                SiteConfig {
                    id: published.id,
                    status: ConfigStatus::Draft,
                    version: published.version,
                    content: published.content,
                    published_at: None,
                    created_at: now,
                    updated_at: now,
                }
            }
        };

        let (logo, avatar) = self.resolve_asset_urls(&draft.content).await?;
        draft.content.logo_url = logo;
        draft.content.avatar_url = avatar;

        Ok(draft)
    }

    /// 解析 Logo / 头像的最终地址。
    ///
    /// 优先级见数据模型 §5.2：有 `*_node_id` 用网盘地址，
    /// 否则用库里存的 `*_url`，都没有就是 `None`（前端显示文字 Logo）。
    async fn resolve_asset_urls(
        &self,
        content: &SiteConfigContent,
    ) -> Result<(Option<String>, Option<String>), AppError> {
        drive_logo::resolve_asset_urls(
            &self.drive,
            content.logo_node_id,
            content.avatar_node_id,
            content.logo_url.as_deref(),
            content.avatar_url.as_deref(),
        )
        .await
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

        // `logo_node_id` / `avatar_node_id` 有值时必须指向一个**对访客可见**的文件。
        // 理由：Logo 要展示给所有访客 —— 指向私有节点会让访客看到裂图。
        // 校验失败报 `10003`（数据模型 §2.6）。
        self.validate_asset_nodes(content).await?;

        let repo = SqlxSiteConfigRepository::new(self.pool.clone());

        // 社交链接的 id 由服务端分配 —— 契约 §2.3。
        // 先读旧草稿，认出哪些条目是"已有的"，其余一律当新条目分配新 id。
        let existing_ids = self.existing_link_ids().await;
        let content = assign_social_link_ids(content, &existing_ids);

        repo.save_draft(&content).await
    }

    /// 校验 Logo / 头像的网盘节点引用。
    ///
    /// 节点必须存在、对访客可见、且是文件。
    async fn validate_asset_nodes(&self, content: &SiteConfigContent) -> Result<(), AppError> {
        if content.logo_node_id.is_none() && content.avatar_node_id.is_none() {
            return Ok(());
        }

        // 解析一遍就够了 —— 解析函数内部就是"存在 + 可见 + 是文件"的完整校验。
        drive_logo::resolve_asset_urls(
            &self.drive,
            content.logo_node_id,
            content.avatar_node_id,
            content.logo_url.as_deref(),
            content.avatar_url.as_deref(),
        )
        .await?;

        Ok(())
    }

    /// 读当前草稿（已发布版本也算）里已存在的社交链接 id。
    ///
    /// 用于区分"前端回传了已有条目"与"前端新增了条目"。
    async fn existing_link_ids(&self) -> Vec<String> {
        let repo = SqlxSiteConfigRepository::new(self.pool.clone());

        let source = match repo.get_draft().await {
            Ok(Some(draft)) => Some(draft.content),
            _ => repo.get_published().await.ok().flatten().map(|p| p.content),
        };

        match source {
            Some(content) => content
                .social_links
                .iter()
                .filter_map(|l| l.id.clone())
                .collect(),
            None => Vec::new(),
        }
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
            id: None,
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
            .map(|i| {
                link(
                    &format!("L{i}"),
                    SocialLinkKind::Github,
                    "https://github.com/j",
                )
            })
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
        let links = vec![link(
            "GitHub",
            SocialLinkKind::Github,
            "mailto:j@example.com",
        )];
        assert!(validate_social_links(&links).is_err());
    }

    // ---- URL 绕过手法（审计实测放行的三类） ----

    #[test]
    fn social_link_rejects_empty_http_host() {
        // `https://` 解析出来是个空 authority，浏览器行为不可预期
        assert!(validate_social_link(&link("GitHub", SocialLinkKind::Github, "https://")).is_err());
        assert!(validate_social_link(&link("GitHub", SocialLinkKind::Github, "http://")).is_err());
    }

    #[test]
    fn social_link_rejects_quote_injection() {
        // 闭合引号后能塞事件处理器
        let l = link(
            "GitHub",
            SocialLinkKind::Github,
            "https://x.com\"onmouseover=alert(1)",
        );
        assert!(validate_social_link(&l).is_err());
    }

    #[test]
    fn social_link_rejects_whitespace_in_url() {
        let l = link("GitHub", SocialLinkKind::Github, "https://x.com/a b");
        assert!(validate_social_link(&l).is_err());
    }

    #[test]
    fn social_link_accepts_normal_urls() {
        assert!(validate_social_link(&link(
            "GitHub",
            SocialLinkKind::Github,
            "https://github.com/x"
        ))
        .is_ok());
        assert!(validate_social_link(&link(
            "GitHub",
            SocialLinkKind::Github,
            "http://github.com/x"
        ))
        .is_ok());
    }

    #[test]
    fn social_link_accepts_site_relative_path() {
        // 站内绝对路径比外链更安全（不会把用户引到站外），照常放行
        assert!(validate_social_link(&link("关于", SocialLinkKind::Custom, "/about")).is_ok());
    }

    #[test]
    fn social_link_rejects_relative_path_with_traversal_or_protocol_relative() {
        // 站内路径同样要挡住目录穿越与协议相对 URL
        assert!(
            validate_social_link(&link("Bad", SocialLinkKind::Custom, "/../etc/passwd")).is_err()
        );
        assert!(
            validate_social_link(&link("Bad", SocialLinkKind::Custom, "//evil.com/x")).is_err()
        );
    }

    #[test]
    fn email_kind_still_accepts_mailto_and_bare_email() {
        // 邮件地址不是 URL 形态，但不会被浏览器当成可执行协议 —— 保持可用
        assert!(
            validate_social_link(&link("邮箱", SocialLinkKind::Email, "mailto:a@b.com")).is_ok()
        );
        assert!(validate_social_link(&link("邮箱", SocialLinkKind::Email, "a@b.com")).is_ok());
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
            "期望 Slogan 上限为 60，实际错误：{err}"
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
            "期望 SEO 描述上限为 160，实际错误：{err}"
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
            .map(|i| {
                link(
                    &format!("L{i}"),
                    SocialLinkKind::Github,
                    "https://github.com/j",
                )
            })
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
        let links = vec![link(
            &"n".repeat(33),
            SocialLinkKind::Github,
            "https://github.com/j",
        )];
        assert!(validate_social_links(&links).is_err());
    }

    #[test]
    fn social_link_with_32_char_name_is_accepted() {
        let links = vec![link(
            &"n".repeat(32),
            SocialLinkKind::Github,
            "https://github.com/j",
        )];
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

    // ---- 社交链接 id 分配（契约 §2.3） ----

    #[test]
    fn social_link_id_format_is_validated() {
        assert!(is_valid_social_link_id("sl_0123456789abcdef"));
        assert!(is_valid_social_link_id("sl_FFFFFFFFFFFFFFFF"));
        // 前缀不对
        assert!(!is_valid_social_link_id("xx_0123456789abcdef"));
        // 长度不对
        assert!(!is_valid_social_link_id("sl_0123456789abcde"));
        assert!(!is_valid_social_link_id("sl_0123456789abcdefg"));
        // 非十六进制
        assert!(!is_valid_social_link_id("sl_0123456789abcdeg"));
        assert!(!is_valid_social_link_id(""));
    }

    #[test]
    fn new_link_without_id_gets_a_generated_one() {
        let content = SiteConfigContent {
            social_links: vec![link(
                "GitHub",
                SocialLinkKind::Github,
                "https://github.com/j",
            )],
            ..Default::default()
        };

        let assigned = assign_social_link_ids(&content, &[]);

        let id = assigned.social_links[0].id.as_deref().expect("应当分配 id");
        assert!(is_valid_social_link_id(id), "id 格式应当合法：{id}");
    }

    #[test]
    fn existing_link_keeps_its_id() {
        let existing = "sl_0123456789abcdef";

        let mut link = link("GitHub", SocialLinkKind::Github, "https://github.com/j");
        link.id = Some(existing.to_string());

        let content = SiteConfigContent {
            social_links: vec![link],
            ..Default::default()
        };

        let assigned = assign_social_link_ids(&content, &[existing.to_string()]);

        assert_eq!(assigned.social_links[0].id.as_deref(), Some(existing));
    }

    #[test]
    fn well_formed_but_unknown_id_is_reassigned() {
        // 格式合法但服务端没有这条 —— 视为新条目
        let mut link = link("GitHub", SocialLinkKind::Github, "https://github.com/j");
        link.id = Some("sl_ffffffffffffffff".to_string());

        let content = SiteConfigContent {
            social_links: vec![link],
            ..Default::default()
        };

        let assigned = assign_social_link_ids(&content, &["sl_0123456789abcdef".to_string()]);

        let id = assigned.social_links[0].id.as_deref().expect("应当分配 id");
        assert_ne!(id, "sl_ffffffffffffffff");
        assert!(is_valid_social_link_id(id));
    }

    #[test]
    fn malformed_id_is_discarded_and_regenerated() {
        // 前端自己造的 id —— 丢弃重新生成
        let mut link = link("GitHub", SocialLinkKind::Github, "https://github.com/j");
        link.id = Some("my-own-id".to_string());

        let content = SiteConfigContent {
            social_links: vec![link],
            ..Default::default()
        };

        let assigned = assign_social_link_ids(&content, &["my-own-id".to_string()]);

        let id = assigned.social_links[0].id.as_deref().expect("应当分配 id");
        assert_ne!(id, "my-own-id");
        assert!(is_valid_social_link_id(id));
    }

    #[test]
    fn mixed_new_and_existing_links_are_handled_independently() {
        let existing = "sl_0123456789abcdef";

        let mut kept = link("老条目", SocialLinkKind::Github, "https://github.com/j");
        kept.id = Some(existing.to_string());
        let fresh = link("新条目", SocialLinkKind::Rss, "https://example.com/rss");

        let content = SiteConfigContent {
            social_links: vec![kept, fresh],
            ..Default::default()
        };

        let assigned = assign_social_link_ids(&content, &[existing.to_string()]);

        assert_eq!(assigned.social_links[0].id.as_deref(), Some(existing));
        let new_id = assigned.social_links[1]
            .id
            .as_deref()
            .expect("新条目应当有 id");
        assert!(is_valid_social_link_id(new_id));
        assert_ne!(new_id, existing);
    }

    #[test]
    fn assignment_does_not_mutate_the_input() {
        // 入参是 handler 拿到的请求体，不该被就地改
        let content = SiteConfigContent {
            social_links: vec![link(
                "GitHub",
                SocialLinkKind::Github,
                "https://github.com/j",
            )],
            ..Default::default()
        };

        let assigned = assign_social_link_ids(&content, &[]);

        assert!(content.social_links[0].id.is_none(), "入参不该被改");
        assert!(assigned.social_links[0].id.is_some());
    }

    #[test]
    fn assigned_ids_are_unique_within_a_list() {
        let content = SiteConfigContent {
            social_links: (0..10)
                .map(|i| {
                    link(
                        &format!("L{i}"),
                        SocialLinkKind::Github,
                        "https://github.com/j",
                    )
                })
                .collect(),
            ..Default::default()
        };

        let assigned = assign_social_link_ids(&content, &[]);

        let ids: std::collections::HashSet<String> = assigned
            .social_links
            .iter()
            .filter_map(|l| l.id.clone())
            .collect();

        assert_eq!(ids.len(), 10, "10 条链接应当拿到 10 个不同的 id");
    }
}
