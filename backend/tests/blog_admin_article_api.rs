//! 博客后台文章接口的集成测试。
//!
//! 覆盖 9 个接口：列表、详情、创建、更新、删除、批量、可见性流转、置顶、阅读量清零。
//!
//! **重点验证乐观并发**：版本不匹配必须报 `409` + `40005`，
//! **不能**报 `10003`（前端会把参数错误当普通表单校验失败，丢掉稿子）。

mod common;

use common::*;

/// 建一个已初始化的后台环境。
async fn admin_app() -> (TestApp, String) {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;
    (app, token)
}

// ---- 列表 ----

#[tokio::test]
async fn admin_list_excludes_drafts_by_default() {
    let (app, token) = admin_app().await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "公开的", "a", "public"),
            SeedArticle::new(2, "私有的", "b", "private"),
            SeedArticle::new(3, "草稿", "c", "draft"),
        ],
    )
    .await;

    let resp = auth_get(&app, &token, "/api/admin/blog/articles").await;
    let data = resp.expect_ok();

    assert_eq!(
        data["items"].as_array().unwrap().len(),
        2,
        "草稿开关默认关，草稿不该出现"
    );
}

#[tokio::test]
async fn admin_list_includes_drafts_when_requested() {
    let (app, token) = admin_app().await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "公开的", "a", "public"),
            SeedArticle::new(2, "草稿", "c", "draft"),
        ],
    )
    .await;

    let resp = auth_get(&app, &token, "/api/admin/blog/articles?include_draft=true").await;
    let data = resp.expect_ok();

    assert_eq!(data["items"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn admin_list_includes_visibility_counts() {
    let (app, token) = admin_app().await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "公开的", "a", "public"),
            SeedArticle::new(2, "私有的", "b", "private"),
            SeedArticle::new(3, "草稿", "c", "draft"),
        ],
    )
    .await;

    let resp = auth_get(&app, &token, "/api/admin/blog/articles").await;
    let data = resp.expect_ok();

    assert_eq!(data["counts"]["all"], 3);
    assert_eq!(data["counts"]["public"], 1);
    assert_eq!(data["counts"]["private"], 1);
    assert_eq!(data["counts"]["draft"], 1);
}

#[tokio::test]
async fn admin_list_filters_by_visibility() {
    let (app, token) = admin_app().await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "公开的", "a", "public"),
            SeedArticle::new(2, "私有的", "b", "private"),
        ],
    )
    .await;

    let resp = auth_get(&app, &token, "/api/admin/blog/articles?visibility=private").await;
    let data = resp.expect_ok();

    let items = data["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["id"], 2);
}

#[tokio::test]
async fn admin_list_rejects_invalid_visibility_filter() {
    let (app, token) = admin_app().await;

    let resp = auth_get(&app, &token, "/api/admin/blog/articles?visibility=bogus").await;
    assert_eq!(resp.code(), 10002);
}

#[tokio::test]
async fn admin_list_searches_by_keyword() {
    let (app, token) = admin_app().await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "Rust 教程", "a", "public"),
            SeedArticle::new(2, "Axum 教程", "b", "public"),
        ],
    )
    .await;

    let resp = auth_get(&app, &token, "/api/admin/blog/articles?keyword=Rust").await;
    let data = resp.expect_ok();

    assert_eq!(data["items"].as_array().unwrap().len(), 1);
}

// ---- 权限 ----

#[tokio::test]
async fn admin_list_requires_authentication() {
    let app = create_test_app().await;

    let resp = get(&app, "/api/admin/blog/articles").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_detail_requires_authentication() {
    let app = create_test_app().await;

    let resp = get(&app, "/api/admin/blog/articles/1").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_create_requires_authentication() {
    let app = create_test_app().await;

    let resp = post_json_with_token(
        &app,
        "/api/admin/blog/articles",
        &serde_json::json!({ "title": "Sneaky Post" }),
        None,
    )
    .await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_update_requires_authentication() {
    let app = create_test_app().await;

    let resp = put_json_no_token(
        &app,
        "/api/admin/blog/articles/1",
        &serde_json::json!({ "title": "Sneaky Edit", "revision": 1 }),
    )
    .await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_delete_requires_authentication() {
    let app = create_test_app().await;

    let resp = delete_with_token(&app, "/api/admin/blog/articles/1", "").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_batch_requires_authentication() {
    let app = create_test_app().await;

    let resp = post_json_with_token(
        &app,
        "/api/admin/blog/articles/batch",
        &serde_json::json!({ "action": "delete", "article_ids": [1] }),
        None,
    )
    .await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_visibility_change_requires_authentication() {
    let app = create_test_app().await;

    let resp = put_json_no_token(
        &app,
        "/api/admin/blog/articles/1/visibility",
        &serde_json::json!({ "visibility": "public" }),
    )
    .await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_top_requires_authentication() {
    let app = create_test_app().await;

    let resp = put_json_no_token(
        &app,
        "/api/admin/blog/articles/1/top",
        &serde_json::json!({ "is_top": true }),
    )
    .await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_view_reset_requires_authentication() {
    let app = create_test_app().await;

    let resp = post_with_token(&app, "/api/admin/blog/articles/1/views/reset", "").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_bulk_view_reset_requires_authentication() {
    let app = create_test_app().await;

    let resp = post_with_token(&app, "/api/admin/blog/articles/views/reset", "").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

// ---- 详情 ----

#[tokio::test]
async fn admin_detail_returns_private_article() {
    // 后台能看私有文章 —— 与访客侧相反
    let (app, token) = admin_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "私有的", "a", "private")]).await;

    let resp = auth_get(&app, &token, "/api/admin/blog/articles/1").await;
    let data = resp.expect_ok();

    assert_eq!(data["id"], 1);
    assert_eq!(data["visibility"], "private");
}

#[tokio::test]
async fn admin_detail_404s_for_missing_article() {
    let (app, token) = admin_app().await;

    let resp = auth_get(&app, &token, "/api/admin/blog/articles/999").await;
    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(resp.code(), 40001);
}

// ---- 创建 ----

#[tokio::test]
async fn admin_create_article_defaults_to_draft() {
    let (app, token) = admin_app().await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles",
        serde_json::json!({ "title": "New Article" }),
    )
    .await;
    let data = resp.expect_ok();

    assert!(data["id"].as_i64().unwrap() > 0);
    assert_eq!(
        article_visibility(&app, data["id"].as_i64().unwrap()).await,
        "draft"
    );
}

#[tokio::test]
async fn admin_create_article_auto_generates_slug() {
    let (app, token) = admin_app().await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles",
        serde_json::json!({ "title": "Hello World" }),
    )
    .await;
    let data = resp.expect_ok();

    assert_eq!(data["slug"], "hello-world");
}

#[tokio::test]
async fn admin_create_article_with_duplicate_slug_gets_numeric_suffix() {
    // 自动生成 → 加数字后缀
    let (app, token) = admin_app().await;

    let first = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles",
        serde_json::json!({ "title": "Hello World" }),
    )
    .await;
    assert_eq!(first.expect_ok()["slug"], "hello-world");

    let second = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles",
        serde_json::json!({ "title": "Hello World" }),
    )
    .await;
    assert_eq!(second.expect_ok()["slug"], "hello-world-2");
}

#[tokio::test]
async fn admin_create_article_with_manual_duplicate_slug_is_rejected() {
    // 手填 → 报错，不自动改写
    let (app, token) = admin_app().await;

    auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles",
        serde_json::json!({ "title": "First Post", "slug": "tech" }),
    )
    .await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles",
        serde_json::json!({ "title": "Second Post", "slug": "tech" }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::CONFLICT);
    assert_eq!(resp.code(), 40002, "手填别名冲突应当报 40002");
}

#[tokio::test]
async fn admin_create_article_rejects_manual_all_digit_slug() {
    let (app, token) = admin_app().await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles",
        serde_json::json!({ "title": "First Post", "slug": "123" }),
    )
    .await;

    assert_eq!(resp.code(), 10003, "纯数字别名应当被拒");
}

#[tokio::test]
async fn admin_create_article_rejects_empty_title() {
    let (app, token) = admin_app().await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles",
        serde_json::json!({ "title": "   " }),
    )
    .await;

    assert_eq!(resp.code(), 10003);
}

#[tokio::test]
async fn admin_create_article_rejects_unknown_category() {
    let (app, token) = admin_app().await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles",
        serde_json::json!({ "title": "Article", "category_id": 999 }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(resp.code(), 40003);
}

#[tokio::test]
async fn admin_create_article_rejects_unknown_tag() {
    let (app, token) = admin_app().await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles",
        serde_json::json!({ "title": "Article", "tag_ids": [999] }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(resp.code(), 40004);
}

#[tokio::test]
async fn admin_create_article_sets_published_at_when_public() {
    let (app, token) = admin_app().await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles",
        serde_json::json!({ "title": "Public Post", "visibility": "public" }),
    )
    .await;
    let id = resp.expect_ok()["id"].as_i64().unwrap();

    assert!(article_published_at(&app, id).await.is_some());
}

#[tokio::test]
async fn admin_create_article_binds_tags() {
    let (app, token) = admin_app().await;
    seed_tag(&app, 1, "Rust", "rust").await;
    seed_tag(&app, 2, "Axum", "axum").await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles",
        serde_json::json!({ "title": "Tagged Post", "tag_ids": [1, 2] }),
    )
    .await;
    let id = resp.expect_ok()["id"].as_i64().unwrap();

    assert_eq!(article_tag_ids(&app, id).await, vec![1, 2]);
}

// ---- 更新（乐观并发） ----

#[tokio::test]
async fn admin_update_article_succeeds_with_correct_revision() {
    let (app, token) = admin_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "旧标题", "a", "public")]).await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1",
        serde_json::json!({
            "title": "新标题",
            "content_md": "新正文",
            "visibility": "public",
            "revision": 1
        }),
    )
    .await;
    resp.expect_ok();

    assert_eq!(article_revision(&app, 1).await, 2, "更新后版本号应当 +1");
}

#[tokio::test]
async fn admin_update_article_with_stale_revision_returns_409_content_modified() {
    let (app, token) = admin_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1",
        serde_json::json!({
            "title": "改标题",
            "content_md": "正文",
            "visibility": "public",
            "revision": 99
        }),
    )
    .await;

    assert_eq!(
        resp.status,
        axum::http::StatusCode::CONFLICT,
        "版本不匹配必须是 409，不是 422"
    );
    assert_eq!(resp.code(), 40005);
    assert_ne!(
        resp.code(),
        10003,
        "绝不能复用 10003 —— 前端会当普通表单校验失败丢掉稿子"
    );

    // ⚠️ 版本号必须是**结构化字段**，不能只塞进 message 文本 ——
    // 前端要拿 current_revision 实现「用我的覆盖」（带上最新版本号重发 PUT），
    // 从中文文案里解析数字不可靠，文案一改就崩。
    let errors = resp
        .body
        .get("errors")
        .and_then(|v| v.as_array())
        .expect("冲突响应必须带 errors 数组");
    let first = errors.first().expect("errors 不能是空数组");
    assert_eq!(
        first.get("field").and_then(|v| v.as_str()),
        Some("revision")
    );
    assert_eq!(
        first.get("expected_revision").and_then(|v| v.as_i64()),
        Some(99),
        "expected_revision 必须是前端带的版本号"
    );
    assert_eq!(
        first.get("current_revision").and_then(|v| v.as_i64()),
        Some(1),
        "current_revision 必须是库里的当前版本号"
    );
}

#[tokio::test]
async fn admin_update_article_without_revision_is_rejected() {
    let (app, token) = admin_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1",
        serde_json::json!({ "title": "改标题", "content_md": "正文", "visibility": "public" }),
    )
    .await;

    assert!(
        resp.status == axum::http::StatusCode::BAD_REQUEST
            || resp.status == axum::http::StatusCode::UNPROCESSABLE_ENTITY,
        "缺 revision 应当报错，实际 {}",
        resp.status
    );
}

#[tokio::test]
async fn admin_update_article_with_duplicate_manual_slug_is_rejected() {
    let (app, token) = admin_app().await;
    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "第一篇", "first", "public"),
            SeedArticle::new(2, "第二篇", "second", "public"),
        ],
    )
    .await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/2",
        serde_json::json!({
            "title": "第二篇",
            "content_md": "正文",
            "visibility": "public",
            "slug": "first",
            "revision": 1
        }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::CONFLICT);
    assert_eq!(resp.code(), 40002);
}

#[tokio::test]
async fn admin_update_article_keeps_same_slug_when_unchanged() {
    let (app, token) = admin_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1",
        serde_json::json!({
            "title": "新标题",
            "content_md": "正文",
            "visibility": "public",
            "slug": "a",
            "revision": 1
        }),
    )
    .await;

    resp.expect_ok();
    assert_eq!(article_slug(&app, 1).await, "a");
}

#[tokio::test]
async fn admin_update_article_syncs_tag_set_without_duplicates() {
    // 反复保存不产生重复关联
    let (app, token) = admin_app().await;
    seed_tag(&app, 1, "Rust", "rust").await;
    seed_tag(&app, 2, "Axum", "axum").await;
    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    // 第一次保存绑 1、2。
    auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1",
        serde_json::json!({
            "title": "文章", "content_md": "正文", "visibility": "public",
            "revision": 1, "tag_ids": [1, 2]
        }),
    )
    .await;
    assert_eq!(article_tag_ids(&app, 1).await, vec![1, 2]);

    // 第二次保存还是 1、2 —— 不该有重复。
    auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1",
        serde_json::json!({
            "title": "文章", "content_md": "正文2", "visibility": "public",
            "revision": 2, "tag_ids": [1, 2]
        }),
    )
    .await;
    assert_eq!(article_tag_ids(&app, 1).await, vec![1, 2]);

    // 第三次改成只有 1 —— 2 应当被解绑。
    auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1",
        serde_json::json!({
            "title": "文章", "content_md": "正文3", "visibility": "public",
            "revision": 3, "tag_ids": [1]
        }),
    )
    .await;
    assert_eq!(article_tag_ids(&app, 1).await, vec![1]);

    // 第四次清空标签 —— 一个都不该剩。
    auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1",
        serde_json::json!({
            "title": "文章", "content_md": "正文4", "visibility": "public",
            "revision": 4, "tag_ids": []
        }),
    )
    .await;
    assert!(article_tag_ids(&app, 1).await.is_empty());
}

#[tokio::test]
async fn admin_update_article_preserves_published_at_when_withdrawn() {
    // 从公开退回草稿 —— 保留原发布时间
    let (app, token) = admin_app().await;
    seed_articles(
        &app,
        &[SeedArticle::new(1, "文章", "a", "public")
            .with_published_at(Some("2026-11-01T00:00:00Z"))],
    )
    .await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1",
        serde_json::json!({
            "title": "文章", "content_md": "正文", "visibility": "draft", "revision": 1
        }),
    )
    .await;
    resp.expect_ok();

    assert_eq!(
        article_published_at(&app, 1).await,
        Some("2026-11-01T00:00:00Z".to_string()),
        "退回草稿时应当保留原发布时间"
    );
}

// ---- 删除 ----

#[tokio::test]
async fn admin_delete_article_removes_it() {
    let (app, token) = admin_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    let resp = auth_delete(&app, &token, "/api/admin/blog/articles/1").await;
    resp.expect_ok();

    assert_eq!(count_articles(&app).await, 0);
}

#[tokio::test]
async fn admin_delete_missing_article_returns_404() {
    let (app, token) = admin_app().await;

    let resp = auth_delete(&app, &token, "/api/admin/blog/articles/999").await;
    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(resp.code(), 40001);
}

// ---- 批量 ----

#[tokio::test]
async fn admin_batch_delete_removes_articles() {
    let (app, token) = admin_app().await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "一", "a", "public"),
            SeedArticle::new(2, "二", "b", "public"),
            SeedArticle::new(3, "三", "c", "public"),
        ],
    )
    .await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles/batch",
        serde_json::json!({ "action": "delete", "article_ids": [1, 2] }),
    )
    .await;
    let data = resp.expect_ok();

    assert_eq!(data["affected"], 2);
    assert_eq!(count_articles(&app).await, 1);
}

#[tokio::test]
async fn admin_batch_reports_missing_ids() {
    let (app, token) = admin_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "一", "a", "public")]).await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles/batch",
        serde_json::json!({ "action": "delete", "article_ids": [1, 999] }),
    )
    .await;
    let data = resp.expect_ok();

    assert_eq!(data["affected"], 1);
    assert_eq!(data["missing_ids"].as_array().unwrap().len(), 1);
    assert_eq!(data["missing_ids"][0], 999);
}

#[tokio::test]
async fn admin_batch_set_visibility_bumps_revision() {
    let (app, token) = admin_app().await;
    seed_articles(
        &app,
        &[SeedArticle::new(1, "一", "a", "draft").with_published_at(None)],
    )
    .await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles/batch",
        serde_json::json!({
            "action": "set_visibility", "article_ids": [1], "visibility": "public"
        }),
    )
    .await;
    resp.expect_ok();

    assert_eq!(article_visibility(&app, 1).await, "public");
    assert_eq!(
        article_revision(&app, 1).await,
        2,
        "批量改可见性也算写路径，版本号必须 +1"
    );
}

#[tokio::test]
async fn admin_batch_rejects_too_many_articles() {
    let (app, token) = admin_app().await;

    let ids: Vec<i64> = (1..=101).collect();
    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles/batch",
        serde_json::json!({ "action": "delete", "article_ids": ids }),
    )
    .await;

    assert_eq!(resp.code(), 40008, "超限应当明确报错，不截断");
}

#[tokio::test]
async fn admin_batch_rejects_unknown_action() {
    let (app, token) = admin_app().await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/articles/batch",
        serde_json::json!({ "action": "explode", "article_ids": [1] }),
    )
    .await;

    assert_eq!(resp.code(), 10002);
}

// ---- 可见性流转 ----

#[tokio::test]
async fn admin_visibility_draft_to_public_writes_published_at() {
    let (app, token) = admin_app().await;
    seed_articles(
        &app,
        &[SeedArticle::new(1, "一", "a", "draft").with_published_at(None)],
    )
    .await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1/visibility",
        serde_json::json!({ "visibility": "public" }),
    )
    .await;
    let data = resp.expect_ok();

    assert_eq!(data["visibility"], "public");
    assert_eq!(data["published_at_set"], true);
    assert!(article_published_at(&app, 1).await.is_some());
}

#[tokio::test]
async fn admin_visibility_public_to_private_preserves_published_at() {
    let (app, token) = admin_app().await;
    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "一", "a", "public")
                .with_published_at(Some("2026-11-01T00:00:00Z")),
        ],
    )
    .await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1/visibility",
        serde_json::json!({ "visibility": "private" }),
    )
    .await;
    let data = resp.expect_ok();

    assert_eq!(data["visibility"], "private");
    assert_eq!(data["published_at_set"], false, "退回私有不是这一次新设的");
    assert_eq!(
        article_published_at(&app, 1).await,
        Some("2026-11-01T00:00:00Z".to_string())
    );
}

#[tokio::test]
async fn admin_visibility_draft_to_private_leaves_published_at_null() {
    let (app, token) = admin_app().await;
    seed_articles(
        &app,
        &[SeedArticle::new(1, "一", "a", "draft").with_published_at(None)],
    )
    .await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1/visibility",
        serde_json::json!({ "visibility": "private" }),
    )
    .await;
    resp.expect_ok();

    assert!(article_published_at(&app, 1).await.is_none());
}

#[tokio::test]
async fn admin_visibility_change_bumps_revision() {
    let (app, token) = admin_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "一", "a", "public")]).await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1/visibility",
        serde_json::json!({ "visibility": "private" }),
    )
    .await;
    resp.expect_ok();

    assert_eq!(article_revision(&app, 1).await, 2);
}

#[tokio::test]
async fn admin_visibility_change_with_stale_revision_returns_409() {
    let (app, token) = admin_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "一", "a", "public")]).await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1/visibility",
        serde_json::json!({ "visibility": "private", "revision": 99 }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::CONFLICT);
    assert_eq!(resp.code(), 40005);
}

#[tokio::test]
async fn admin_visibility_change_404s_for_missing_article() {
    let (app, token) = admin_app().await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/999/visibility",
        serde_json::json!({ "visibility": "public" }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
}

// ---- 置顶 ----

#[tokio::test]
async fn admin_set_top_toggles_flag_and_bumps_revision() {
    let (app, token) = admin_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "一", "a", "public")]).await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/articles/1/top",
        serde_json::json!({ "is_top": true }),
    )
    .await;
    let data = resp.expect_ok();

    assert_eq!(data["is_top"], true);
    assert_eq!(article_revision(&app, 1).await, 2);
}

// ---- 阅读量清零 ----

#[tokio::test]
async fn admin_reset_single_view_count() {
    let (app, token) = admin_app().await;
    seed_articles(
        &app,
        &[SeedArticle::new(1, "一", "a", "public").with_views(42)],
    )
    .await;

    let resp = auth_post(&app, &token, "/api/admin/blog/articles/1/views/reset").await;
    let data = resp.expect_ok();

    assert_eq!(data["previous_count"], 42);
    assert_eq!(article_view_count(&app, 1).await, 0);
}

#[tokio::test]
async fn admin_reset_single_view_count_does_not_bump_revision() {
    // 阅读量是计数器不是内容 —— 不该打断正在编辑的自动保存
    let (app, token) = admin_app().await;
    seed_articles(
        &app,
        &[SeedArticle::new(1, "一", "a", "public").with_views(42)],
    )
    .await;

    auth_post(&app, &token, "/api/admin/blog/articles/1/views/reset").await;

    assert_eq!(article_revision(&app, 1).await, 1);
}

#[tokio::test]
async fn admin_reset_all_view_counts() {
    let (app, token) = admin_app().await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "一", "a", "public").with_views(10),
            SeedArticle::new(2, "二", "b", "public").with_views(20),
            SeedArticle::new(3, "三", "c", "public").with_views(0),
        ],
    )
    .await;

    let resp = auth_post(&app, &token, "/api/admin/blog/articles/views/reset").await;
    let data = resp.expect_ok();

    assert_eq!(data["affected"], 2, "已经为 0 的不该算被修改");
    assert_eq!(data["previous_total"], 30);
    assert_eq!(article_view_count(&app, 1).await, 0);
    assert_eq!(article_view_count(&app, 2).await, 0);
}
