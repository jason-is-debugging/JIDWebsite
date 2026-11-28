//! 站点配置内容字段的校验测试（长度、格式、URL）。

use super::*;
use crate::models::{HomeSettings, SocialLink, SocialLinkKind};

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
