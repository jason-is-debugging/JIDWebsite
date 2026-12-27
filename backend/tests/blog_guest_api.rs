//! 博客访客侧接口的集成测试。
//!
//! 覆盖 6 个访客接口：列表、详情、分类、标签云、检索、相邻文章。
//!
//! **重点验证明见性**：私有 / 草稿文章对访客一律 404，不返回 403。

mod common;

use common::*;

/// 建一个只有一篇公开文章的库。
async fn setup_public_only() -> (TestApp, String) {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    seed_articles(
        &app,
        &[SeedArticle::new(1, "公开文章", "public-post", "public")],
    )
    .await;

    (app, token)
}

// ---- 列表 ----

#[tokio::test]
async fn guest_list_returns_public_articles_only() {
    let app = create_test_app().await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "公开的", "pub", "public"),
            SeedArticle::new(2, "私有的", "priv", "private"),
            SeedArticle::new(3, "草稿", "draft", "draft"),
        ],
    )
    .await;

    let resp = get(&app, "/api/blog/articles").await;
    let data = resp.expect_ok();

    let items = data["items"].as_array().expect("items 应当是数组");
    assert_eq!(items.len(), 1, "只应返回公开文章");
    assert_eq!(items[0]["id"], 1);
    // ⚠️ 分页字段**平铺**（阶段一契约 §1.4 的统一结构），不嵌套 `pagination`
    assert_eq!(data["total"], 1);
    assert!(
        data.get("pagination").is_none(),
        "分页不能嵌套在 pagination 里 —— 阶段一契约 §1.4 定的是平铺"
    );
}

#[tokio::test]
async fn guest_list_orders_top_articles_first() {
    let app = create_test_app().await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "普通的", "normal", "public"),
            SeedArticle::new(2, "置顶的", "top", "public").with_top(),
        ],
    )
    .await;

    let resp = get(&app, "/api/blog/articles").await;
    let data = resp.expect_ok();

    let items = data["items"].as_array().unwrap();
    assert_eq!(items[0]["id"], 2, "置顶文章应当排第一");
    assert_eq!(items[0]["is_top"], true);
}

#[tokio::test]
async fn guest_list_supports_pagination() {
    let app = create_test_app().await;

    let articles: Vec<SeedArticle> = (1..=5)
        .map(|i| {
            SeedArticle::new(
                i,
                Box::leak(format!("文章 {i}").into_boxed_str()),
                Box::leak(format!("post-{i}").into_boxed_str()),
                "public",
            )
        })
        .collect();
    seed_articles(&app, &articles).await;

    let resp = get(&app, "/api/blog/articles?page=2&page_size=2").await;
    let data = resp.expect_ok();

    assert_eq!(data["page"], 2);
    assert_eq!(data["page_size"], 2);
    assert_eq!(data["total"], 5);
    assert_eq!(data["items"].as_array().unwrap().len(), 2);
    assert!(
        data.get("pagination").is_none(),
        "分页字段必须平铺 —— 阶段一契约 §1.4"
    );
    assert!(
        data.get("total_pages").is_none(),
        "total_pages 由前端自己算 —— 阶段一契约 §1.4 没有这个字段"
    );
}

#[tokio::test]
async fn guest_list_clamps_page_size_to_maximum() {
    let app = create_test_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "一", "a", "public")]).await;

    // 请求 999 条 —— 应当被夹到上限 50。
    let resp = get(&app, "/api/blog/articles?page_size=999").await;
    let data = resp.expect_ok();

    assert_eq!(data["page_size"], 50);
}

#[tokio::test]
async fn guest_list_rejects_invalid_sort() {
    let app = create_test_app().await;

    let resp = get(&app, "/api/blog/articles?sort=nonsense").await;
    assert_eq!(resp.status, axum::http::StatusCode::BAD_REQUEST);
    assert_eq!(resp.code(), 10002, "非法排序值应当报参数错误");
}

#[tokio::test]
async fn guest_list_rejects_invalid_tag_mode() {
    let app = create_test_app().await;

    let resp = get(&app, "/api/blog/articles?tag_mode=xor").await;
    assert_eq!(resp.code(), 10002);
}

#[tokio::test]
async fn guest_list_filters_by_category_slug() {
    let app = create_test_app().await;
    seed_category(&app, 1, "技术", "tech", 0).await;
    seed_category(&app, 2, "生活", "life", 1).await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "技术文", "tech-post", "public").with(1),
            SeedArticle::new(2, "生活文", "life-post", "public").with(2),
        ],
    )
    .await;

    let resp = get(&app, "/api/blog/articles?category=tech").await;
    let data = resp.expect_ok();

    let items = data["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["id"], 1);
}

#[tokio::test]
async fn guest_list_with_unknown_category_returns_empty_not_error() {
    let app = create_test_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "一", "a", "public")]).await;

    let resp = get(&app, "/api/blog/articles?category=nonexistent").await;
    assert_eq!(resp.code(), 0, "分类不存在不该报错");
    assert_eq!(resp.expect_ok()["items"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn guest_list_filters_by_tag_with_and_mode() {
    let app = create_test_app().await;
    seed_tag(&app, 1, "Rust", "rust").await;
    seed_tag(&app, 2, "Axum", "axum").await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "只有 Rust", "a", "public"),
            SeedArticle::new(2, "两个都有", "b", "public"),
            SeedArticle::new(3, "只有 Axum", "c", "public"),
        ],
    )
    .await;

    bind_article_tag(&app, 1, 1).await;
    bind_article_tag(&app, 2, 1).await;
    bind_article_tag(&app, 2, 2).await;
    bind_article_tag(&app, 3, 2).await;

    // AND 模式：同时有 Rust 与 Axum —— 只有第 2 篇。
    let resp = get(&app, "/api/blog/articles?tags=rust,axum&tag_mode=and").await;
    let data = resp.expect_ok();
    let items = data["items"].as_array().unwrap();

    assert_eq!(items.len(), 1, "AND 模式应当只返回同时命中两个标签的");
    assert_eq!(items[0]["id"], 2);
}

#[tokio::test]
async fn guest_list_filters_by_tag_with_or_mode() {
    let app = create_test_app().await;
    seed_tag(&app, 1, "Rust", "rust").await;
    seed_tag(&app, 2, "Axum", "axum").await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "只有 Rust", "a", "public"),
            SeedArticle::new(2, "两个都有", "b", "public"),
            SeedArticle::new(3, "只有 Axum", "c", "public"),
        ],
    )
    .await;

    bind_article_tag(&app, 1, 1).await;
    bind_article_tag(&app, 2, 1).await;
    bind_article_tag(&app, 2, 2).await;
    bind_article_tag(&app, 3, 2).await;

    // OR 模式：命中任一即可 —— 3 篇全中。
    let resp = get(&app, "/api/blog/articles?tags=rust,axum&tag_mode=or").await;
    let data = resp.expect_ok();

    assert_eq!(data["items"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn guest_list_defaults_to_and_mode() {
    let app = create_test_app().await;
    seed_tag(&app, 1, "Rust", "rust").await;
    seed_tag(&app, 2, "Axum", "axum").await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "只有 Rust", "a", "public"),
            SeedArticle::new(2, "两个都有", "b", "public"),
        ],
    )
    .await;

    bind_article_tag(&app, 1, 1).await;
    bind_article_tag(&app, 2, 1).await;
    bind_article_tag(&app, 2, 2).await;

    // 不传 tag_mode —— 默认 AND。
    let resp = get(&app, "/api/blog/articles?tags=rust,axum").await;
    let data = resp.expect_ok();

    assert_eq!(data["items"].as_array().unwrap().len(), 1);
}

// ---- 详情 ----

#[tokio::test]
async fn guest_detail_returns_article_by_id() {
    let (app, _token) = setup_public_only().await;

    let resp = get(&app, "/api/blog/articles/1").await;
    let data = resp.expect_ok();

    assert_eq!(data["id"], 1);
    assert_eq!(data["title"], "公开文章");
    assert_eq!(data["slug"], "public-post");
}

#[tokio::test]
async fn guest_detail_returns_article_by_slug() {
    let (app, _token) = setup_public_only().await;

    let resp = get(&app, "/api/blog/articles/public-post").await;
    let data = resp.expect_ok();

    assert_eq!(data["id"], 1);
}

#[tokio::test]
async fn guest_detail_includes_prev_and_next() {
    // 契约 B-47：相邻信息放在详情响应里（少一次往返）。
    let app = create_test_app().await;

    let articles: Vec<SeedArticle> = (1..=3)
        .map(|i| {
            SeedArticle::new(
                i,
                Box::leak(format!("文章 {i}").into_boxed_str()),
                Box::leak(format!("post-{i}").into_boxed_str()),
                "public",
            )
        })
        .collect();
    seed_articles(&app, &articles).await;

    // 中间那篇：上一篇和下一篇都有
    let resp = get(&app, "/api/blog/articles/2").await;
    let data = resp.expect_ok();

    assert!(
        data.get("prev").is_some(),
        "详情响应必须带 prev 字段（哪怕是 null）"
    );
    assert!(
        data.get("next").is_some(),
        "详情响应必须带 next 字段（哪怕是 null）"
    );
    assert_eq!(data["prev"]["id"], 1);
    assert_eq!(data["next"]["id"], 3);

    // 第一篇：没有上一篇
    let resp = get(&app, "/api/blog/articles/1").await;
    let data = resp.expect_ok();
    assert!(data["prev"].is_null(), "第一篇没有上一篇");
    assert_eq!(data["next"]["id"], 2);

    // 最后一篇：没有下一篇
    let resp = get(&app, "/api/blog/articles/3").await;
    let data = resp.expect_ok();
    assert_eq!(data["prev"]["id"], 2);
    assert!(data["next"].is_null(), "最后一篇没有下一篇");
}

#[tokio::test]
async fn guest_detail_neighbors_can_be_scoped_to_category() {
    // 从分类筛选页进详情页时，相邻只在同分类内找。
    let app = create_test_app().await;

    let articles: Vec<SeedArticle> = (1..=3)
        .map(|i| {
            SeedArticle::new(
                i,
                Box::leak(format!("文章 {i}").into_boxed_str()),
                Box::leak(format!("post-{i}").into_boxed_str()),
                "public",
            )
        })
        .collect();
    seed_articles(&app, &articles).await;

    // 不带 category → 全局相邻
    let resp = get(&app, "/api/blog/articles/2").await;
    let data = resp.expect_ok();
    assert_eq!(data["prev"]["id"], 1);

    // 带一个不存在的分类 → 没有相邻（而不是报错）
    let resp = get(&app, "/api/blog/articles/2?category=no-such").await;
    let data = resp.expect_ok();
    assert!(data["prev"].is_null(), "限定到空分类时没有相邻");
    assert!(data["next"].is_null(), "限定到空分类时没有相邻");
}

#[tokio::test]
async fn guest_detail_hides_private_article_as_404() {
    let app = create_test_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "私有的", "priv", "private")]).await;

    let resp = get(&app, "/api/blog/articles/1").await;

    assert_eq!(
        resp.status,
        axum::http::StatusCode::NOT_FOUND,
        "私有文章对访客应当是 404"
    );
    assert_eq!(resp.code(), 30002);
}

#[tokio::test]
async fn guest_detail_hides_draft_article_as_404() {
    let app = create_test_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "草稿", "draft", "draft")]).await;

    let resp = get(&app, "/api/blog/articles/1").await;

    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(resp.code(), 30002);
}

#[tokio::test]
async fn guest_detail_returns_404_for_missing_article() {
    let app = create_test_app().await;

    let resp = get(&app, "/api/blog/articles/999").await;

    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(resp.code(), 30002);
}

#[tokio::test]
async fn private_and_missing_articles_are_indistinguishable() {
    // 关键的安全断言 —— 不泄露资源存在性
    let app = create_test_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "私有的", "priv", "private")]).await;

    let private_resp = get(&app, "/api/blog/articles/1").await;
    let missing_resp = get(&app, "/api/blog/articles/999").await;

    assert_eq!(private_resp.status, missing_resp.status);
    assert_eq!(private_resp.code(), missing_resp.code());
    assert_eq!(
        private_resp.message(),
        missing_resp.message(),
        "私有文章与不存在文章的错误文案必须完全一样"
    );
}

#[tokio::test]
async fn guest_detail_includes_word_count_and_reading_minutes() {
    let app = create_test_app().await;
    seed_articles(
        &app,
        &[SeedArticle::new(1, "一", "a", "public").with_content("这是正文，一共十个字符左右。")],
    )
    .await;

    let resp = get(&app, "/api/blog/articles/1").await;
    let data = resp.expect_ok();

    assert!(data["word_count"].as_u64().unwrap() > 0);
    assert!(
        data["reading_minutes"].as_i64().unwrap() >= 1,
        "阅读分钟数最小值是 1，不该返回 0"
    );
}

// ---- 分类 ----

#[tokio::test]
async fn guest_categories_include_counts() {
    let app = create_test_app().await;
    seed_category(&app, 1, "技术", "tech", 0).await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "公开的", "a", "public").with(1),
            SeedArticle::new(2, "私有的", "b", "private").with(1),
            SeedArticle::new(3, "草稿", "c", "draft").with(1),
        ],
    )
    .await;

    let resp = get(&app, "/api/blog/categories").await;
    let data = resp.expect_ok();

    let items = data["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["article_count"], 1, "访客侧只算公开文章");
}

#[tokio::test]
async fn guest_categories_keep_empty_categories() {
    // 分类是导航结构 —— 0 篇也要返回
    let app = create_test_app().await;
    seed_category(&app, 1, "空的", "empty", 0).await;

    let resp = get(&app, "/api/blog/categories").await;
    let data = resp.expect_ok();

    let items = data["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "0 篇的分类也该返回");
    assert_eq!(items[0]["article_count"], 0);
}

#[tokio::test]
async fn guest_categories_are_sorted_by_sort_order() {
    let app = create_test_app().await;
    seed_category(&app, 1, "第二", "second", 2).await;
    seed_category(&app, 2, "第一", "first", 1).await;

    let resp = get(&app, "/api/blog/categories").await;
    let data = resp.expect_ok();

    let items = data["items"].as_array().unwrap();
    assert_eq!(items[0]["slug"], "first");
    assert_eq!(items[1]["slug"], "second");
}

// ---- 标签云 ----

#[tokio::test]
async fn guest_tag_cloud_includes_counts() {
    let app = create_test_app().await;
    seed_tag(&app, 1, "Rust", "rust").await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "公开的", "a", "public"),
            SeedArticle::new(2, "私有的", "b", "private"),
        ],
    )
    .await;

    bind_article_tag(&app, 1, 1).await;
    bind_article_tag(&app, 2, 1).await;

    let resp = get(&app, "/api/blog/tags").await;
    let data = resp.expect_ok();

    let items = data["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["article_count"], 1, "访客侧只算公开文章");
    assert_eq!(data["total"], 1);
}

#[tokio::test]
async fn guest_tag_cloud_excludes_empty_tags() {
    // 标签是话题聚合 —— 0 篇不返回
    let app = create_test_app().await;
    seed_tag(&app, 1, "没人用", "unused").await;

    let resp = get(&app, "/api/blog/tags").await;
    let data = resp.expect_ok();

    assert_eq!(data["items"].as_array().unwrap().len(), 0);
    assert_eq!(data["total"], 0);
}

// ---- 检索 ----

#[tokio::test]
async fn guest_search_finds_by_keyword() {
    let app = create_test_app().await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "Rust 教程", "a", "public").with_content("学习 Rust 的最佳实践"),
            SeedArticle::new(2, "Axum 教程", "b", "public").with_content("用 Axum 写 Web 服务"),
        ],
    )
    .await;

    let resp = get(&app, "/api/blog/search?keyword=Rust").await;
    let data = resp.expect_ok();

    assert_eq!(data["items"].as_array().unwrap().len(), 1);
    assert_eq!(data["keyword"], "Rust");
}

#[tokio::test]
async fn guest_search_response_includes_search_mode() {
    let app = create_test_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "一", "a", "public")]).await;

    let resp = get(&app, "/api/blog/search?keyword=一").await;
    let data = resp.expect_ok();

    let mode = data["search_mode"]
        .as_str()
        .expect("应当带 search_mode 字段");
    assert!(
        mode == "fts5" || mode == "like",
        "search_mode 只能是 fts5 或 like，实际：{mode}"
    );
}

#[tokio::test]
async fn guest_search_hides_private_articles() {
    let app = create_test_app().await;

    seed_articles(
        &app,
        &[SeedArticle::new(1, "私有内容", "a", "private").with_content("包含关键词 Rust")],
    )
    .await;

    let resp = get(&app, "/api/blog/search?keyword=Rust").await;
    let data = resp.expect_ok();

    assert_eq!(
        data["items"].as_array().unwrap().len(),
        0,
        "检索不该返回私有文章"
    );
}

#[tokio::test]
async fn guest_search_with_empty_keyword_returns_all_public() {
    let app = create_test_app().await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "公开的", "a", "public"),
            SeedArticle::new(2, "私有的", "b", "private"),
        ],
    )
    .await;

    let resp = get(&app, "/api/blog/search?keyword=").await;
    let data = resp.expect_ok();

    assert_eq!(data["items"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn guest_search_combines_keyword_category_and_tag() {
    let app = create_test_app().await;
    seed_category(&app, 1, "技术", "tech", 0).await;
    seed_tag(&app, 1, "Rust", "rust").await;
    seed_tag(&app, 2, "Axum", "axum").await;

    seed_articles(
        &app,
        &[
            // 三条件全中。
            SeedArticle::new(1, "命中", "a", "public")
                .with(1)
                .with_content("Rust 异步编程"),
            // 分类不对。
            SeedArticle::new(2, "分类不对", "b", "public").with_content("Rust 异步编程"),
            // 标签不对。
            SeedArticle::new(3, "标签不对", "c", "public")
                .with(1)
                .with_content("Rust 异步编程"),
        ],
    )
    .await;

    bind_article_tag(&app, 1, 1).await;
    bind_article_tag(&app, 3, 2).await;

    let resp = get(
        &app,
        "/api/blog/search?keyword=Rust&category=tech&tags=rust",
    )
    .await;
    let data = resp.expect_ok();

    let items = data["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "三个条件应当同时生效");
    assert_eq!(items[0]["id"], 1);
}

// ---- 相邻文章 ----

#[tokio::test]
async fn guest_neighbors_returns_prev_and_next() {
    let app = create_test_app().await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "第一篇", "a", "public")
                .with_published_at(Some("2026-11-01T00:00:00Z")),
            SeedArticle::new(2, "第二篇", "b", "public")
                .with_published_at(Some("2026-11-02T00:00:00Z")),
            SeedArticle::new(3, "第三篇", "c", "public")
                .with_published_at(Some("2026-11-03T00:00:00Z")),
        ],
    )
    .await;

    let resp = get(&app, "/api/blog/articles/2/neighbors").await;
    let data = resp.expect_ok();

    assert_eq!(data["prev"]["id"], 1);
    assert_eq!(data["next"]["id"], 3);
}

#[tokio::test]
async fn guest_neighbors_are_null_at_boundaries() {
    let app = create_test_app().await;

    seed_articles(
        &app,
        &[SeedArticle::new(1, "唯一一篇", "a", "public")
            .with_published_at(Some("2026-11-01T00:00:00Z"))],
    )
    .await;

    let resp = get(&app, "/api/blog/articles/1/neighbors").await;
    let data = resp.expect_ok();

    assert!(data["prev"].is_null());
    assert!(data["next"].is_null());
}

#[tokio::test]
async fn guest_neighbors_skip_private_articles() {
    let app = create_test_app().await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "第一篇", "a", "public")
                .with_published_at(Some("2026-11-01T00:00:00Z")),
            SeedArticle::new(2, "私有的", "b", "private")
                .with_published_at(Some("2026-11-02T00:00:00Z")),
            SeedArticle::new(3, "第三篇", "c", "public")
                .with_published_at(Some("2026-11-03T00:00:00Z")),
        ],
    )
    .await;

    let resp = get(&app, "/api/blog/articles/3/neighbors").await;
    let data = resp.expect_ok();

    assert_eq!(data["prev"]["id"], 1, "私有文章不该出现在相邻列表里");
}

#[tokio::test]
async fn guest_neighbors_404_for_private_article() {
    let app = create_test_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "私有的", "a", "private")]).await;

    let resp = get(&app, "/api/blog/articles/1/neighbors").await;
    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
}
