//! 博客数据类型的单元测试。
//!
//! 单独成文件 —— `mod.rs` 只放类型定义，测试放一起会让文件超长。

use super::*;

#[test]
fn visibility_round_trips() {
    for v in [Visibility::Public, Visibility::Private, Visibility::Draft] {
        assert_eq!(Visibility::from_str_lossy(v.as_str()), v);
    }
}

#[test]
fn unknown_visibility_falls_back_to_draft() {
    // 不可见比可见安全 —— 脏数据不该意外把草稿公开出去
    assert_eq!(Visibility::from_str_lossy("garbage"), Visibility::Draft);
}

#[test]
fn visibility_public_check() {
    assert!(Visibility::Public.is_public());
    assert!(!Visibility::Private.is_public());
    assert!(!Visibility::Draft.is_public());
}

#[test]
fn article_sort_parses_known_values_only() {
    assert_eq!(ArticleSort::from_query("latest"), Some(ArticleSort::Latest));
    assert_eq!(ArticleSort::from_query("oldest"), Some(ArticleSort::Oldest));
    assert_eq!(ArticleSort::from_query("hot"), Some(ArticleSort::Hot));
    assert_eq!(ArticleSort::from_query("updated_at"), None);
    assert_eq!(ArticleSort::from_query(""), None);
}

#[test]
fn admin_sort_differs_from_guest_sort() {
    // 后台默认按更新时间，访客默认按发布时间 —— 两种场景本来就该不同
    assert_eq!(
        AdminArticleSort::from_query("updated_at"),
        Some(AdminArticleSort::UpdatedAt)
    );
    assert_eq!(ArticleSort::from_query("updated_at"), None);
}

#[test]
fn every_sort_ends_with_id() {
    // 稳定性的硬性要求：全序唯一，分页不重不漏
    for sort in [ArticleSort::Latest, ArticleSort::Oldest, ArticleSort::Hot] {
        assert!(
            sort.order_by().contains("a.id"),
            "{:?} 的排序必须以 id 收尾",
            sort
        );
    }
    for sort in [
        AdminArticleSort::UpdatedAt,
        AdminArticleSort::PublishedAt,
        AdminArticleSort::ViewCount,
    ] {
        assert!(
            sort.order_by().contains("a.id"),
            "{:?} 的排序必须以 id 收尾",
            sort
        );
    }
}

#[test]
fn guest_sort_puts_top_first() {
    for sort in [ArticleSort::Latest, ArticleSort::Oldest, ArticleSort::Hot] {
        assert!(
            sort.order_by().starts_with("a.is_top DESC"),
            "{:?} 必须置顶优先",
            sort
        );
    }
}

#[test]
fn admin_sort_does_not_prioritise_top() {
    // 置顶只在访客列表生效（冲突记录 B-49）
    for sort in [
        AdminArticleSort::UpdatedAt,
        AdminArticleSort::PublishedAt,
        AdminArticleSort::ViewCount,
    ] {
        assert!(
            !sort.order_by().contains("is_top"),
            "{:?} 不该参与置顶优先",
            sort
        );
    }
}

#[test]
fn tag_match_mode_parses_known_values_only() {
    assert_eq!(TagMatchMode::from_query("and"), Some(TagMatchMode::And));
    assert_eq!(TagMatchMode::from_query("or"), Some(TagMatchMode::Or));
    assert_eq!(TagMatchMode::from_query("AND"), None);
}

#[test]
fn slug_format_accepts_lowercase_digits_and_dash() {
    assert!(slug::is_valid_format("tech"));
    assert!(slug::is_valid_format("tech-2"));
    assert!(slug::is_valid_format("a1-b2"));
    assert!(!slug::is_valid_format("Tech"));
    assert!(!slug::is_valid_format("tech_notes"));
    assert!(!slug::is_valid_format(""));
    assert!(!slug::is_valid_format(&"a".repeat(65)));
}

#[test]
fn slug_detects_all_digit_strings() {
    assert!(slug::is_all_digits("123"));
    assert!(slug::is_all_digits("0"));
    assert!(!slug::is_all_digits("12a"));
    assert!(!slug::is_all_digits(""));
}

#[test]
fn slug_generates_from_title() {
    assert_eq!(
        slug::generate("Hello World"),
        Some("hello-world".to_string())
    );
    assert_eq!(slug::generate("Rust 异步"), Some("rust".to_string()));
    assert_eq!(
        slug::generate("  Spaced  Out  "),
        Some("spaced-out".to_string())
    );
}

#[test]
fn slug_generation_fails_for_non_latin_titles() {
    // 全中文标题不生成 —— 要求手填别名，不做拼音转换
    assert_eq!(slug::generate("技术"), None);
    assert_eq!(slug::generate("   "), None);
    assert_eq!(slug::generate("!!!"), None);
}

#[test]
fn slug_generation_truncates_to_max_len() {
    let long = "a".repeat(100);
    let generated = slug::generate(&long).unwrap();
    assert_eq!(generated.len(), slug::MAX_LEN);
}

#[test]
fn slug_prefix_applies_only_to_digit_strings() {
    assert_eq!(slug::prefix_if_digits("123"), "post-123");
    assert_eq!(slug::prefix_if_digits("tech"), "tech");
}

#[test]
fn slug_suffix_stays_within_max_len() {
    let base = "a".repeat(64);
    let suffixed = slug::with_suffix(&base, 2);
    assert!(suffixed.len() <= slug::MAX_LEN);
    assert!(suffixed.ends_with("-2"));
}

#[test]
fn slug_suffix_increments() {
    assert_eq!(slug::with_suffix("tech", 2), "tech-2");
    assert_eq!(slug::with_suffix("tech", 3), "tech-3");
}

#[test]
fn summary_extraction_strips_markdown() {
    let md = "# 标题\n\n这是一段**加粗**文字，有 `代码` 和 [链接](http://x)。";
    let summary = summary::auto_extract(md);
    assert!(summary.contains("标题"));
    assert!(summary.contains("加粗"));
    assert!(summary.contains("链接"));
    assert!(!summary.contains("**"));
    assert!(!summary.contains("http://x"));
}

#[test]
fn summary_extraction_skips_code_blocks() {
    let md = "前面\n\n```rust\nlet x = 1;\n```\n\n后面";
    let summary = summary::auto_extract(md);
    assert!(summary.contains("前面"));
    assert!(summary.contains("后面"));
    assert!(!summary.contains("let x"));
}

#[test]
fn summary_extraction_truncates_to_150_chars() {
    let md = "字".repeat(300);
    assert_eq!(summary::auto_extract(&md).chars().count(), 150);
}

#[test]
fn summary_of_empty_content_is_empty_string() {
    // 草稿没有正文时不该有一段凭空生成的摘要
    assert_eq!(summary::auto_extract(""), "");
    assert_eq!(summary::auto_extract("   \n\n  "), "");
}

#[test]
fn word_count_counts_chinese_per_character() {
    // 中文按字数算
    assert_eq!(word_count::count("中文三个字"), 5);
}

#[test]
fn word_count_counts_english_per_word() {
    assert_eq!(word_count::count("hello world"), 2);
    assert_eq!(word_count::count("hello, world!"), 2);
}

#[test]
fn word_count_mixes_chinese_and_english() {
    assert_eq!(word_count::count("Rust 异步编程"), 1 + 4);
}

#[test]
fn reading_minutes_is_at_least_one() {
    // 后端不返回 0 —— "少于 1 分钟"是前端的呈现选择
    assert_eq!(word_count::reading_minutes(""), 1);
    assert_eq!(word_count::reading_minutes("短"), 1);
}

#[test]
fn reading_minutes_rounds_up() {
    let md = "字".repeat(301);
    assert_eq!(word_count::reading_minutes(&md), 2);
    let md = "字".repeat(300);
    assert_eq!(word_count::reading_minutes(&md), 1);
}

#[test]
fn tag_color_round_trips() {
    for c in [
        TagColor::Default,
        TagColor::Primary,
        TagColor::Success,
        TagColor::Warning,
        TagColor::Danger,
        TagColor::Info,
    ] {
        assert_eq!(TagColor::from_str_lossy(c.as_str()), c);
    }
    assert_eq!(TagColor::from_str_lossy("#ff0000"), TagColor::Default);
}

#[test]
fn delete_strategies_parse_known_values_only() {
    assert_eq!(
        CategoryDeleteStrategy::from_query("migrate"),
        Some(CategoryDeleteStrategy::Migrate)
    );
    assert_eq!(
        CategoryDeleteStrategy::from_query("delete"),
        None,
        "delete 不是分类删除的合法策略"
    );
    assert_eq!(
        TagDeleteStrategy::from_query("unbind"),
        Some(TagDeleteStrategy::Unbind)
    );
    assert_eq!(
        TagDeleteStrategy::from_query("migrate"),
        None,
        "标签删除没有迁移策略（冲突记录 B-61）"
    );
}

#[test]
fn batch_actions_parse_known_values_only() {
    assert_eq!(BatchAction::from_query("delete"), Some(BatchAction::Delete));
    assert_eq!(
        BatchAction::from_query("set_visibility"),
        Some(BatchAction::SetVisibility)
    );
    assert_eq!(BatchAction::from_query("publish"), None);
}
