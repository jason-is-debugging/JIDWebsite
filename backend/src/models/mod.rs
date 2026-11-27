//! 数据模型与领域类型。
//!
//! 这里定义跨层传递的结构体。数据库行 → model → DTO 的转换放在各自模块里，
//! 不在模型上塞数据库细节。
//!
//! 主键一律用自增整数 `BIGINT`（契约 §2.0）。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 管理员账号 ID。
pub type AdminId = i64;
/// 会话 ID。
pub type SessionId = i64;
/// 站点配置版本 ID。
pub type ConfigId = i64;

/// 角色。本站只有两级角色，无注册。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Guest,
    Admin,
}

/// 社交链接类型。决定前端选哪个内置图标。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SocialLinkKind {
    Github,
    Email,
    Rss,
    Twitter,
    Weibo,
    Bilibili,
    Zhihu,
    Custom,
}

impl SocialLinkKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SocialLinkKind::Github => "github",
            SocialLinkKind::Email => "email",
            SocialLinkKind::Rss => "rss",
            SocialLinkKind::Twitter => "twitter",
            SocialLinkKind::Weibo => "weibo",
            SocialLinkKind::Bilibili => "bilibili",
            SocialLinkKind::Zhihu => "zhihu",
            SocialLinkKind::Custom => "custom",
        }
    }

    /// 解析字符串。未知值归为 `custom`，避免脏数据让接口 500。
    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "github" => SocialLinkKind::Github,
            "email" => SocialLinkKind::Email,
            "rss" => SocialLinkKind::Rss,
            "twitter" => SocialLinkKind::Twitter,
            "weibo" => SocialLinkKind::Weibo,
            "bilibili" => SocialLinkKind::Bilibili,
            "zhihu" => SocialLinkKind::Zhihu,
            _ => SocialLinkKind::Custom,
        }
    }

    /// 按类型推断默认图标。
    pub fn default_icon(self) -> &'static str {
        match self {
            SocialLinkKind::Github => "mdi:github",
            SocialLinkKind::Email => "mdi:email",
            SocialLinkKind::Rss => "mdi:rss",
            SocialLinkKind::Twitter => "mdi:twitter",
            SocialLinkKind::Weibo => "mdi:sina-weibo",
            SocialLinkKind::Bilibili => "mdi:bilibili",
            SocialLinkKind::Zhihu => "mdi:zhihu",
            SocialLinkKind::Custom => "mdi:link-variant",
        }
    }
}

/// 管理员账号。
#[derive(Debug, Clone)]
pub struct AdminUser {
    pub id: AdminId,
    pub username: String,
    /// Argon2id 哈希串，格式为 `$argon2id$v=19$...`。
    pub password_hash: String,
    pub created_at: DateTime<Utc>,
}

/// 会话记录。数据库里存的是 token 摘要，不是明文。
#[derive(Debug, Clone)]
pub struct Session {
    pub id: SessionId,
    pub admin_id: AdminId,
    /// token 的 SHA-256 摘要（十六进制，64 字符）。
    pub token_hash: String,
    pub user_agent: Option<String>,
    pub ip_address: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
    pub last_used_at: DateTime<Utc>,
}

/// 社交链接。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SocialLink {
    /// 显示名，1 ~ 32 字符。
    pub name: String,
    /// 类型，决定图标。
    pub kind: SocialLinkKind,
    /// 跳转地址。`kind=email` 时是 `mailto:` 或裸邮箱，其余是 http/https。
    pub url: String,
    /// 图标标识，留空则按 `kind` 推断。
    #[serde(default)]
    pub icon: Option<String>,
    /// 是否启用。停用的不显示在前台。
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// 升序排列权重。
    #[serde(default)]
    pub sort_order: i32,
}

fn default_true() -> bool {
    true
}

/// 首页聚合区块配置。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomeSettings {
    /// 是否展示博客聚合区块。
    pub show_blog: bool,
    /// 是否展示网盘聚合区块。
    pub show_drive: bool,
    /// 博客区块条数，1 ~ 20。
    pub blog_count: i32,
    /// 网盘区块条数，1 ~ 20。
    pub drive_count: i32,
}

impl Default for HomeSettings {
    fn default() -> Self {
        Self {
            show_blog: true,
            show_drive: true,
            blog_count: 5,
            drive_count: 5,
        }
    }
}

/// 站点配置内容。
///
/// 数据库里是逐列存储的（契约 §2.3），模型层把它收拢成一块，方便整体读写。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteConfigContent {
    pub site_name: String,
    pub logo_url: Option<String>,
    pub avatar_url: Option<String>,
    pub slogan: Option<String>,
    pub seo_description: Option<String>,
    pub footer_copyright: Option<String>,
    pub icp_number: Option<String>,
    /// 关于页正文（Markdown 源码）。原样返回，由前端统一渲染组件处理。
    pub about_md: Option<String>,
    pub email: Option<String>,
    /// 社交链接列表。
    #[serde(default)]
    pub social_links: Vec<SocialLink>,
    /// 首页聚合区块配置。
    #[serde(default)]
    pub home: HomeSettings,
}

impl Default for SiteConfigContent {
    fn default() -> Self {
        Self {
            site_name: String::new(),
            logo_url: None,
            avatar_url: None,
            slogan: None,
            seo_description: None,
            footer_copyright: None,
            icp_number: None,
            about_md: None,
            email: None,
            social_links: Vec::new(),
            home: HomeSettings::default(),
        }
    }
}

/// 站点配置版本状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ConfigStatus {
    Draft,
    Published,
}

impl ConfigStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ConfigStatus::Draft => "draft",
            ConfigStatus::Published => "published",
        }
    }

    /// 解析数据库里的字符串。未知值视为草稿，避免读到脏数据直接崩掉。
    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "published" => ConfigStatus::Published,
            _ => ConfigStatus::Draft,
        }
    }
}

/// 站点配置版本。
///
/// 同一时刻草稿最多一行，已发布版本可多行保留历史；生效版本 = `version` 最大的 published。
#[derive(Debug, Clone)]
pub struct SiteConfig {
    pub id: ConfigId,
    pub status: ConfigStatus,
    pub version: i32,
    pub content: SiteConfigContent,
    pub published_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// 初始化状态查询结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetupStatus {
    /// 是否已存在管理员账号（= 是否已初始化）。
    pub initialized: bool,
    /// 网页初始化入口是否可用。
    pub web_setup_available: bool,
    /// 已初始化时返回管理员用户名，未初始化为 `null`。
    pub admin_username: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_status_round_trips() {
        assert_eq!(
            ConfigStatus::from_str_lossy(ConfigStatus::Published.as_str()),
            ConfigStatus::Published
        );
        assert_eq!(
            ConfigStatus::from_str_lossy(ConfigStatus::Draft.as_str()),
            ConfigStatus::Draft
        );
    }

    #[test]
    fn unknown_config_status_falls_back_to_draft() {
        // 脏数据不该让整个接口 500
        assert_eq!(ConfigStatus::from_str_lossy("garbage"), ConfigStatus::Draft);
    }

    #[test]
    fn social_link_kind_round_trips() {
        for kind in [
            SocialLinkKind::Github,
            SocialLinkKind::Email,
            SocialLinkKind::Rss,
            SocialLinkKind::Twitter,
            SocialLinkKind::Weibo,
            SocialLinkKind::Bilibili,
            SocialLinkKind::Zhihu,
            SocialLinkKind::Custom,
        ] {
            assert_eq!(SocialLinkKind::from_str_lossy(kind.as_str()), kind);
        }
    }

    #[test]
    fn unknown_social_link_kind_becomes_custom() {
        assert_eq!(
            SocialLinkKind::from_str_lossy("mastodon"),
            SocialLinkKind::Custom
        );
    }

    #[test]
    fn home_settings_default_matches_contract() {
        let home = HomeSettings::default();
        assert!(home.show_blog);
        assert!(home.show_drive);
        assert_eq!(home.blog_count, 5);
        assert_eq!(home.drive_count, 5);
    }

    #[test]
    fn social_link_enabled_defaults_to_true() {
        let link: SocialLink =
            serde_json::from_str(r#"{"name":"GitHub","kind":"github","url":"https://github.com/j"}"#)
                .expect("反序列化应当成功");
        assert!(link.enabled);
        assert_eq!(link.sort_order, 0);
        assert_eq!(link.kind, SocialLinkKind::Github);
    }

    #[test]
    fn site_config_content_tolerates_missing_optional_fields() {
        let content: SiteConfigContent =
            serde_json::from_str(r#"{"site_name":"JID"}"#).expect("反序列化应当成功");
        assert_eq!(content.site_name, "JID");
        assert!(content.logo_url.is_none());
        assert!(content.social_links.is_empty());
    }}
