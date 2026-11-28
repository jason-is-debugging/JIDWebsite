//! 草稿与已发布版本差异比较的测试。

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
