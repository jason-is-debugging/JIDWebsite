//! 博客后台分类与标签接口的集成测试。
//!
//! 覆盖 10 个接口：分类列表 / 创建 / 更新 / 删除 / 影响预检，
//! 标签列表 / 创建 / 更新 / 删除 / 影响预检。
//!
//! **重点验证删除策略**：
//! - 分类：`migrate` / `uncategorize` / `delete_articles` 三种必须**显式实现**，
//!   `ON DELETE SET NULL` 只是兜底安全网。
//! - 标签：默认只解绑，文章本身不受影响。

mod common;

use common::*;

/// 建一个已初始化的后台环境。
async fn admin_app() -> (TestApp, String) {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;
    (app, token)
}

// ---- 分类：列表 ----

#[tokio::test]
async fn admin_categories_include_all_counts() {
    let (app, token) = admin_app().await;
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

    let resp = auth_get(&app, &token, "/api/admin/blog/categories").await;
    let data = resp.expect_ok();

    let items = data["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["article_count"], 1, "公开文章数");
    assert_eq!(items[0]["article_count_all"], 3, "全部文章数");
}

#[tokio::test]
async fn admin_categories_include_empty_categories() {
    // 后台要看到 0 篇的分类 —— 管理员要能清理
    let (app, token) = admin_app().await;
    seed_category(&app, 1, "空的", "empty", 0).await;

    let resp = auth_get(&app, &token, "/api/admin/blog/categories").await;
    let data = resp.expect_ok();

    assert_eq!(data["items"].as_array().unwrap().len(), 1);
}

// ---- 分类：创建 ----

#[tokio::test]
async fn admin_create_category_auto_generates_slug() {
    let (app, token) = admin_app().await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/categories",
        serde_json::json!({ "name": "Tech" }),
    )
    .await;
    let data = resp.expect_ok();

    assert_eq!(data["slug"], "tech");
}

#[tokio::test]
async fn admin_create_category_rejects_duplicate_name() {
    // 分类名唯一 —— 与 slug 冲突是**两件事**，分开报
    let (app, token) = admin_app().await;

    auth_post_json(
        &app,
        &token,
        "/api/admin/blog/categories",
        serde_json::json!({ "name": "Tech" }),
    )
    .await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/categories",
        serde_json::json!({ "name": "Tech", "slug": "other-slug" }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::CONFLICT);
    assert_eq!(resp.code(), 40006, "名称冲突应当报 40006");
}

#[tokio::test]
async fn admin_create_category_rejects_duplicate_slug() {
    // slug 冲突报 40002 —— 与名称冲突分开
    let (app, token) = admin_app().await;

    auth_post_json(
        &app,
        &token,
        "/api/admin/blog/categories",
        serde_json::json!({ "name": "技术", "slug": "tech" }),
    )
    .await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/categories",
        serde_json::json!({ "name": "别的名字", "slug": "tech" }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::CONFLICT);
    assert_eq!(resp.code(), 40002, "别名冲突应当报 40002");
}

#[tokio::test]
async fn admin_create_category_rejects_empty_name() {
    let (app, token) = admin_app().await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/categories",
        serde_json::json!({ "name": "  " }),
    )
    .await;

    assert_eq!(resp.code(), 10003);
}

// ---- 分类：更新 ----

#[tokio::test]
async fn admin_update_category_works() {
    let (app, token) = admin_app().await;
    seed_category(&app, 1, "旧名", "old", 0).await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/categories/1",
        serde_json::json!({ "name": "新名", "slug": "new", "sort_order": 3 }),
    )
    .await;
    resp.expect_ok();

    let resp = auth_get(&app, &token, "/api/admin/blog/categories").await;
    let data = resp.expect_ok();
    let items = data["items"].as_array().unwrap();

    assert_eq!(items[0]["name"], "新名");
    assert_eq!(items[0]["slug"], "new");
    assert_eq!(items[0]["sort_order"], 3);
}

#[tokio::test]
async fn admin_update_category_rejects_duplicate_name() {
    let (app, token) = admin_app().await;
    seed_category(&app, 1, "技术", "tech", 0).await;
    seed_category(&app, 2, "生活", "life", 1).await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/categories/2",
        serde_json::json!({ "name": "技术" }),
    )
    .await;

    assert_eq!(resp.code(), 40006);
}

#[tokio::test]
async fn admin_update_category_allows_keeping_own_name() {
    // 改别的字段时保留原名不该报冲突
    let (app, token) = admin_app().await;
    seed_category(&app, 1, "技术", "tech", 0).await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/categories/1",
        serde_json::json!({ "name": "技术", "sort_order": 5 }),
    )
    .await;

    resp.expect_ok();
}

#[tokio::test]
async fn admin_update_missing_category_returns_404() {
    let (app, token) = admin_app().await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/categories/999",
        serde_json::json!({ "name": "新名" }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(resp.code(), 40003);
}

// ---- 分类：影响预检 ----

#[tokio::test]
async fn admin_category_delete_preview_lists_affected_articles() {
    let (app, token) = admin_app().await;
    seed_category(&app, 1, "技术", "tech", 0).await;
    seed_category(&app, 2, "生活", "life", 1).await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "公开的", "a", "public").with(1),
            SeedArticle::new(2, "私有的", "b", "private").with(1),
        ],
    )
    .await;

    let resp = auth_get(&app, &token, "/api/admin/blog/categories/1/delete-preview").await;
    let data = resp.expect_ok();

    assert_eq!(data["affected_articles"], 2);
    assert_eq!(data["articles"].as_array().unwrap().len(), 2);
    assert_eq!(data["has_other_categories"], true);

    // 有别的分类时，`migrate` 才可用。
    let strategies: Vec<&str> = data["strategies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["value"].as_str().unwrap())
        .collect();
    assert!(strategies.contains(&"migrate"));
    assert!(strategies.contains(&"uncategorize"));
    assert!(strategies.contains(&"delete_articles"));
    assert_eq!(data["migrate_targets"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn admin_category_delete_preview_hides_migrate_without_other_categories() {
    let (app, token) = admin_app().await;
    seed_category(&app, 1, "唯一", "only", 0).await;

    let resp = auth_get(&app, &token, "/api/admin/blog/categories/1/delete-preview").await;
    let data = resp.expect_ok();

    assert_eq!(data["has_other_categories"], false);

    let strategies: Vec<&str> = data["strategies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["value"].as_str().unwrap())
        .collect();
    assert!(
        !strategies.contains(&"migrate"),
        "没有别的分类时不该提供迁移选项"
    );
}

#[tokio::test]
async fn admin_category_delete_preview_404s_for_missing_category() {
    let (app, token) = admin_app().await;

    let resp = auth_get(&app, &token, "/api/admin/blog/categories/999/delete-preview").await;
    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(resp.code(), 40003);
}

// ---- 分类：删除策略 ----

#[tokio::test]
async fn admin_delete_category_with_migrate_moves_articles() {
    // ⚠️ **迁移必须显式实现** —— 只靠 FK 的 SET NULL 会被覆盖
    let (app, token) = admin_app().await;
    seed_category(&app, 1, "旧分类", "old", 0).await;
    seed_category(&app, 2, "新分类", "new", 1).await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "一", "a", "public").with(1),
            SeedArticle::new(2, "二", "b", "public").with(1),
        ],
    )
    .await;

    let resp = auth_delete(
        &app,
        &token,
        "/api/admin/blog/categories/1?strategy=migrate&target_category_id=2",
    )
    .await;
    let data = resp.expect_ok();

    assert_eq!(data["strategy"], "migrate");
    assert_eq!(data["affected_articles"], 2);

    // 文章的分类都变成新分类，而不是 NULL。
    assert_eq!(article_category_id(&app, 1).await, Some(2));
    assert_eq!(article_category_id(&app, 2).await, Some(2));
    assert_eq!(count_categories(&app).await, 1);
}

#[tokio::test]
async fn admin_delete_category_with_uncategorize_clears_category() {
    let (app, token) = admin_app().await;
    seed_category(&app, 1, "分类", "cat", 0).await;

    seed_articles(
        &app,
        &[SeedArticle::new(1, "一", "a", "public").with(1)],
    )
    .await;

    let resp = auth_delete(
        &app,
        &token,
        "/api/admin/blog/categories/1?strategy=uncategorize",
    )
    .await;
    let data = resp.expect_ok();

    assert_eq!(data["strategy"], "uncategorize");
    assert_eq!(data["affected_articles"], 1);
    assert_eq!(article_category_id(&app, 1).await, None);
    assert_eq!(count_articles(&app).await, 1, "文章本身不该被删");
}

#[tokio::test]
async fn admin_delete_category_with_delete_articles_removes_articles() {
    let (app, token) = admin_app().await;
    seed_category(&app, 1, "分类", "cat", 0).await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "一", "a", "public").with(1),
            SeedArticle::new(2, "二", "b", "public").with(1),
            SeedArticle::new(3, "别的", "c", "public"),
        ],
    )
    .await;

    let resp = auth_delete(
        &app,
        &token,
        "/api/admin/blog/categories/1?strategy=delete_articles",
    )
    .await;
    let data = resp.expect_ok();

    assert_eq!(data["strategy"], "delete_articles");
    assert_eq!(data["deleted_articles"], 2);
    assert_eq!(count_articles(&app).await, 1, "只剩不在该分类的文章");
}

#[tokio::test]
async fn admin_delete_category_defaults_to_uncategorize() {
    let (app, token) = admin_app().await;
    seed_category(&app, 1, "分类", "cat", 0).await;
    seed_articles(
        &app,
        &[SeedArticle::new(1, "一", "a", "public").with(1)],
    )
    .await;

    let resp = auth_delete(&app, &token, "/api/admin/blog/categories/1").await;
    let data = resp.expect_ok();

    assert_eq!(data["strategy"], "uncategorize");
    assert_eq!(article_category_id(&app, 1).await, None);
}

#[tokio::test]
async fn admin_delete_category_with_migrate_requires_target() {
    let (app, token) = admin_app().await;
    seed_category(&app, 1, "分类", "cat", 0).await;
    seed_category(&app, 2, "目标", "target", 1).await;

    let resp = auth_delete(
        &app,
        &token,
        "/api/admin/blog/categories/1?strategy=migrate",
    )
    .await;

    assert!(resp.status == axum::http::StatusCode::BAD_REQUEST
        || resp.status == axum::http::StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn admin_delete_category_with_migrate_rejects_self_as_target() {
    let (app, token) = admin_app().await;
    seed_category(&app, 1, "分类", "cat", 0).await;

    let resp = auth_delete(
        &app,
        &token,
        "/api/admin/blog/categories/1?strategy=migrate&target_category_id=1",
    )
    .await;

    assert!(resp.status == axum::http::StatusCode::BAD_REQUEST
        || resp.status == axum::http::StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn admin_delete_category_rejects_invalid_strategy() {
    let (app, token) = admin_app().await;
    seed_category(&app, 1, "分类", "cat", 0).await;

    let resp = auth_delete(
        &app,
        &token,
        "/api/admin/blog/categories/1?strategy=nonsense",
    )
    .await;

    assert_eq!(resp.code(), 40009, "非法策略应当报 40009");
}

#[tokio::test]
async fn admin_delete_missing_category_returns_404() {
    let (app, token) = admin_app().await;

    let resp = auth_delete(&app, &token, "/api/admin/blog/categories/999").await;
    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(resp.code(), 40003);
}

// ---- 标签：列表 ----

#[tokio::test]
async fn admin_tags_include_empty_tags() {
    // 后台要看到 0 篇的标签
    let (app, token) = admin_app().await;
    seed_tag(&app, 1, "没人用", "unused").await;

    let resp = auth_get(&app, &token, "/api/admin/blog/tags").await;
    let data = resp.expect_ok();

    assert_eq!(data["items"].as_array().unwrap().len(), 1);
    assert_eq!(data["items"][0]["article_count_all"], 0);
}

#[tokio::test]
async fn admin_tags_include_counts() {
    let (app, token) = admin_app().await;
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

    let resp = auth_get(&app, &token, "/api/admin/blog/tags").await;
    let data = resp.expect_ok();

    assert_eq!(data["items"][0]["article_count"], 1);
    assert_eq!(data["items"][0]["article_count_all"], 2);
}

// ---- 标签：创建 ----

#[tokio::test]
async fn admin_create_tag_auto_generates_slug() {
    let (app, token) = admin_app().await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/tags",
        serde_json::json!({ "name": "Rust" }),
    )
    .await;
    let data = resp.expect_ok();

    assert_eq!(data["slug"], "rust");
}

#[tokio::test]
async fn admin_create_tag_with_duplicate_name_only_warns() {
    // ⚠️ **同名标签只警告不报错**（需求 J-27）
    let (app, token) = admin_app().await;

    auth_post_json(
        &app,
        &token,
        "/api/admin/blog/tags",
        serde_json::json!({ "name": "Rust" }),
    )
    .await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/tags",
        serde_json::json!({ "name": "Rust" }),
    )
    .await;
    let data = resp.expect_ok();

    assert!(
        !data["warnings"].as_array().unwrap().is_empty(),
        "同名标签应当给出警告"
    );
    assert_eq!(count_tags(&app).await, 2, "同名标签仍然要建出来");
}

#[tokio::test]
async fn admin_create_tag_rejects_duplicate_slug() {
    let (app, token) = admin_app().await;

    auth_post_json(
        &app,
        &token,
        "/api/admin/blog/tags",
        serde_json::json!({ "name": "Rust", "slug": "rust" }),
    )
    .await;

    let resp = auth_post_json(
        &app,
        &token,
        "/api/admin/blog/tags",
        serde_json::json!({ "name": "别的", "slug": "rust" }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::CONFLICT);
    assert_eq!(resp.code(), 40002);
}

// ---- 标签：更新 ----

#[tokio::test]
async fn admin_update_tag_works() {
    let (app, token) = admin_app().await;
    seed_tag(&app, 1, "旧名", "old").await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/tags/1",
        serde_json::json!({ "name": "新名", "slug": "new", "color": "primary" }),
    )
    .await;
    let data = resp.expect_ok();

    assert_eq!(data["name"], "新名");
    assert_eq!(data["slug"], "new");
    assert_eq!(data["color"], "primary");
}

#[tokio::test]
async fn admin_update_tag_rejects_invalid_color() {
    let (app, token) = admin_app().await;
    seed_tag(&app, 1, "标签", "tag").await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/tags/1",
        serde_json::json!({ "name": "标签", "color": "chartreuse" }),
    )
    .await;

    assert_eq!(resp.code(), 10002);
}

#[tokio::test]
async fn admin_update_missing_tag_returns_404() {
    let (app, token) = admin_app().await;

    let resp = auth_put_json(
        &app,
        &token,
        "/api/admin/blog/tags/999",
        serde_json::json!({ "name": "标签" }),
    )
    .await;

    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(resp.code(), 40004);
}

// ---- 标签：影响预检与删除 ----

#[tokio::test]
async fn admin_tag_delete_preview_lists_affected_articles() {
    let (app, token) = admin_app().await;
    seed_tag(&app, 1, "Rust", "rust").await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "一", "a", "public"),
            SeedArticle::new(2, "二", "b", "public"),
        ],
    )
    .await;
    bind_article_tag(&app, 1, 1).await;
    bind_article_tag(&app, 2, 1).await;

    let resp = auth_get(&app, &token, "/api/admin/blog/tags/1/delete-preview").await;
    let data = resp.expect_ok();

    assert_eq!(data["affected_articles"], 2);
    assert_eq!(data["articles"].as_array().unwrap().len(), 2);

    let strategies: Vec<&str> = data["strategies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["value"].as_str().unwrap())
        .collect();
    assert!(strategies.contains(&"unbind"));
    assert!(strategies.contains(&"delete_articles"));
}

#[tokio::test]
async fn admin_delete_tag_defaults_to_unbind_only() {
    // ⚠️ **默认只解绑** —— 文章本身完全不受影响
    let (app, token) = admin_app().await;
    seed_tag(&app, 1, "Rust", "rust").await;

    seed_articles(
        &app,
        &[SeedArticle::new(1, "一", "a", "public")],
    )
    .await;
    bind_article_tag(&app, 1, 1).await;

    let resp = auth_delete(&app, &token, "/api/admin/blog/tags/1").await;
    let data = resp.expect_ok();

    assert_eq!(data["strategy"], "unbind");
    assert_eq!(data["unbound_articles"], 1);
    assert_eq!(data["deleted_articles"], 0);
    assert_eq!(count_articles(&app).await, 1, "文章不该被删");
    assert!(article_tag_ids(&app, 1).await.is_empty());
    assert_eq!(count_tags(&app).await, 0);
}

#[tokio::test]
async fn admin_delete_tag_with_delete_articles_removes_articles() {
    let (app, token) = admin_app().await;
    seed_tag(&app, 1, "Rust", "rust").await;

    seed_articles(
        &app,
        &[
            SeedArticle::new(1, "带标签", "a", "public"),
            SeedArticle::new(2, "不带标签", "b", "public"),
        ],
    )
    .await;
    bind_article_tag(&app, 1, 1).await;

    let resp = auth_delete(
        &app,
        &token,
        "/api/admin/blog/tags/1?strategy=delete_articles",
    )
    .await;
    let data = resp.expect_ok();

    assert_eq!(data["deleted_articles"], 1);
    assert_eq!(count_articles(&app).await, 1, "只剩不带标签的文章");
}

#[tokio::test]
async fn admin_delete_tag_rejects_invalid_strategy() {
    let (app, token) = admin_app().await;
    seed_tag(&app, 1, "Rust", "rust").await;

    let resp = auth_delete(&app, &token, "/api/admin/blog/tags/1?strategy=nonsense").await;

    assert_eq!(resp.code(), 40009);
}

#[tokio::test]
async fn admin_delete_missing_tag_returns_404() {
    let (app, token) = admin_app().await;

    let resp = auth_delete(&app, &token, "/api/admin/blog/tags/999").await;
    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);
    assert_eq!(resp.code(), 40004);
}

// ---- 权限 ----

#[tokio::test]
async fn admin_categories_requires_authentication() {
    let app = create_test_app().await;

    let resp = get(&app, "/api/admin/blog/categories").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_create_category_requires_authentication() {
    let app = create_test_app().await;

    let resp = post_json_with_token(
        &app,
        "/api/admin/blog/categories",
        &serde_json::json!({ "name": "偷偷建" }),
        None,
    )
    .await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_update_category_requires_authentication() {
    let app = create_test_app().await;

    let resp = put_json_no_token(
        &app,
        "/api/admin/blog/categories/1",
        &serde_json::json!({ "name": "偷偷改" }),
    )
    .await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_delete_category_requires_authentication() {
    let app = create_test_app().await;

    let resp = delete_with_token(&app, "/api/admin/blog/categories/1", "").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_category_delete_preview_requires_authentication() {
    let app = create_test_app().await;

    let resp = get(&app, "/api/admin/blog/categories/1/delete-preview").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_tags_requires_authentication() {
    let app = create_test_app().await;

    let resp = get(&app, "/api/admin/blog/tags").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_create_tag_requires_authentication() {
    let app = create_test_app().await;

    let resp = post_json_with_token(
        &app,
        "/api/admin/blog/tags",
        &serde_json::json!({ "name": "偷偷建" }),
        None,
    )
    .await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_update_tag_requires_authentication() {
    let app = create_test_app().await;

    let resp = put_json_no_token(
        &app,
        "/api/admin/blog/tags/1",
        &serde_json::json!({ "name": "偷偷改" }),
    )
    .await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_delete_tag_requires_authentication() {
    let app = create_test_app().await;

    let resp = delete_with_token(&app, "/api/admin/blog/tags/1", "").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_tag_delete_preview_requires_authentication() {
    let app = create_test_app().await;

    let resp = get(&app, "/api/admin/blog/tags/1/delete-preview").await;
    assert_eq!(resp.status, axum::http::StatusCode::UNAUTHORIZED);
}
