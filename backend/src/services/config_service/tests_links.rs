//! 社交链接的字段校验与前台过滤测试。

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
