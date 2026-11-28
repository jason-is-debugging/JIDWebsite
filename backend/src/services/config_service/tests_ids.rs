//! 社交链接 id 的分配与维护规则测试（契约 §2.3）。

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
