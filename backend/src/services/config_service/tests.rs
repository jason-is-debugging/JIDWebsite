//! 站点配置服务的单元测试。
//!
//! 逻辑拆在 `mod.rs` / `content.rs` / `links.rs` / `compare.rs` 里，
//! 测试单独放一个文件 —— 加起来超过 400 行，混在一起会超限。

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
    assert!(validate_social_link(&link("Bad", SocialLinkKind::Custom, "/../etc/passwd")).is_err());
    assert!(validate_social_link(&link("Bad", SocialLinkKind::Custom, "//evil.com/x")).is_err());
}

#[test]
fn email_kind_still_accepts_mailto_and_bare_email() {
    // 邮件地址不是 URL 形态，但不会被浏览器当成可执行协议 —— 保持可用
    assert!(validate_social_link(&link("邮箱", SocialLinkKind::Email, "mailto:a@b.com")).is_ok());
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
