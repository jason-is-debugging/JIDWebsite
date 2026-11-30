//! 阅读量计数与封面解析的集成测试。
//!
//! **重点验证两个易错点**：
//!
//! ① 封面：节点存在 + 对访客可见 → 网盘地址；
//!    节点不存在 / 不可见 → `cover_url = null`，
//!    但 **`cover_node_id` 保留原值**（不自动清空）。
//!
//! ⑧ 阅读量去重：cookie + IP 两个因子，24 小时时间窗。

mod common;

use common::*;

/// 造一个网盘节点。返回节点 ID。
///
/// `is_public` 决定访客能不能看到。
async fn seed_drive_node(app: &TestApp, name: &str, is_public: bool) -> i64 {
    let pool = app.pool.clone();

    let row = sqlx::query(
        "INSERT INTO drive_node (name, parent_id, kind, path, permission, created_at, updated_at)
         VALUES (?, NULL, 'file', ?, ?, '2026-11-19T00:00:00Z', '2026-11-19T00:00:00Z')
         RETURNING id",
    )
    .bind(name)
    .bind(format!("/files/{name}"))
    .bind(if is_public { "public" } else { "private" })
    .fetch_one(&pool)
    .await
    .expect("插入网盘节点应当成功");

    sqlx::Row::get(&row, "id")
}

// ---- 封面解析 ----

#[tokio::test]
async fn cover_resolves_to_drive_url_for_public_node() {
    let app = create_test_app().await;
    let node_id = seed_drive_node(&app, "cover.png", true).await;

    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    // 把封面节点指上去。
    sqlx::query("UPDATE article SET cover_node_id = ? WHERE id = 1")
        .bind(node_id)
        .execute(&app.pool)
        .await
        .unwrap();

    let resp = get(&app, "/api/blog/articles/1").await;
    let data = resp.expect_ok();

    assert_eq!(
        data["cover_url"].as_str(),
        Some(format!("/api/drive/files/{node_id}/content").as_str()),
        "公开节点的封面应当是网盘地址"
    );
    assert_eq!(data["cover_node_id"], node_id);
}

#[tokio::test]
async fn cover_is_null_for_private_node_but_keeps_node_id() {
    // ⚠️ **静默降级** —— 节点不可见时 cover_url = null，
    //    但 cover_node_id 保留原值（不自动清空）
    let app = create_test_app().await;
    let node_id = seed_drive_node(&app, "private-cover.png", false).await;

    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    sqlx::query("UPDATE article SET cover_node_id = ? WHERE id = 1")
        .bind(node_id)
        .execute(&app.pool)
        .await
        .unwrap();

    let resp = get(&app, "/api/blog/articles/1").await;
    let data = resp.expect_ok();

    assert!(data["cover_url"].is_null(), "不可见节点的封面应当降级为 null");
    assert_eq!(
        data["cover_node_id"], node_id,
        "cover_node_id 应当保留原值，不自动清空"
    );
}

#[tokio::test]
async fn cover_node_id_is_cleared_when_node_is_deleted() {
    // FK 的 `ON DELETE SET NULL` —— 节点被删 → 封面引用自动置空
    // （数据模型 §三 的外键汇总表明确如此）
    let app = create_test_app().await;
    let node_id = seed_drive_node(&app, "gone.png", true).await;

    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    sqlx::query("UPDATE article SET cover_node_id = ? WHERE id = 1")
        .bind(node_id)
        .execute(&app.pool)
        .await
        .unwrap();

    sqlx::query("DELETE FROM drive_node WHERE id = ?")
        .bind(node_id)
        .execute(&app.pool)
        .await
        .unwrap();

    let resp = get(&app, "/api/blog/articles/1").await;
    let data = resp.expect_ok();

    assert!(
        data["cover_url"].is_null(),
        "节点没了，封面应当降级为 null"
    );
    assert!(
        data["cover_node_id"].is_null(),
        "FK 的 SET NULL 应当把引用置空"
    );
}

#[tokio::test]
async fn cover_node_id_is_kept_when_node_temporarily_unavailable() {
    // ⚠️ **接口层不自动清空 cover_node_id** ——
    // 节点只是"暂时看不见"（权限改成私有）时，引用要原样保留。
    // 管理员把权限改回来，封面就回来了 —— 不该被接口层擅自清掉。
    let app = create_test_app().await;
    let node_id = seed_drive_node(&app, "temp-private.png", true).await;

    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    sqlx::query("UPDATE article SET cover_node_id = ? WHERE id = 1")
        .bind(node_id)
        .execute(&app.pool)
        .await
        .unwrap();

    // 节点改成私有 —— 访客看不到了，但行还在。
    sqlx::query("UPDATE drive_node SET permission = 'private' WHERE id = ?")
        .bind(node_id)
        .execute(&app.pool)
        .await
        .unwrap();

    let resp = get(&app, "/api/blog/articles/1").await;
    let data = resp.expect_ok();

    assert!(data["cover_url"].is_null());
    assert_eq!(
        data["cover_node_id"], node_id,
        "节点只是暂时不可见时，cover_node_id 应当保留原值"
    );

    // 改回公开 —— 封面回来了。
    sqlx::query("UPDATE drive_node SET permission = 'public' WHERE id = ?")
        .bind(node_id)
        .execute(&app.pool)
        .await
        .unwrap();

    let resp = get(&app, "/api/blog/articles/1").await;
    let data = resp.expect_ok();
    assert_eq!(
        data["cover_url"].as_str(),
        Some(format!("/api/drive/files/{node_id}/content").as_str())
    );
}

#[tokio::test]
async fn cover_uses_external_url_when_no_node_reference() {
    // 没有节点引用 → 用管理员手填的外部地址（逃生舱）
    let app = create_test_app().await;

    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    sqlx::query("UPDATE article SET cover_url = 'https://example.com/c.png' WHERE id = 1")
        .execute(&app.pool)
        .await
        .unwrap();

    let resp = get(&app, "/api/blog/articles/1").await;
    let data = resp.expect_ok();

    assert_eq!(data["cover_url"], "https://example.com/c.png");
    assert!(data["cover_node_id"].is_null());
}

#[tokio::test]
async fn admin_detail_reports_cover_warning() {
    // 后台要能看到封面问题 —— 访客看不到
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    // 节点改成私有 —— 后台详情要报 `node_private`。
    let node_id = seed_drive_node(&app, "warned.png", true).await;
    sqlx::query("UPDATE article SET cover_node_id = ? WHERE id = 1")
        .bind(node_id)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE drive_node SET permission = 'private' WHERE id = ?")
        .bind(node_id)
        .execute(&app.pool)
        .await
        .unwrap();

    let resp = auth_get(&app, &token, "/api/admin/blog/articles/1").await;
    let data = resp.expect_ok();

    assert_eq!(
        data["cover_warning"].as_str(),
        Some("node_private"),
        "后台详情应当报告封面节点不可见"
    );
}

#[tokio::test]
async fn admin_detail_has_no_cover_warning_for_valid_cover() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;
    let node_id = seed_drive_node(&app, "ok.png", true).await;

    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;
    sqlx::query("UPDATE article SET cover_node_id = ? WHERE id = 1")
        .bind(node_id)
        .execute(&app.pool)
        .await
        .unwrap();

    let resp = auth_get(&app, &token, "/api/admin/blog/articles/1").await;
    let data = resp.expect_ok();

    assert!(
        data["cover_warning"].is_null(),
        "封面正常时不该有警告"
    );
}

#[tokio::test]
async fn admin_detail_reports_private_cover_warning() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;
    let node_id = seed_drive_node(&app, "private.png", false).await;

    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    sqlx::query("UPDATE article SET cover_node_id = ? WHERE id = 1")
        .bind(node_id)
        .execute(&app.pool)
        .await
        .unwrap();

    let resp = auth_get(&app, &token, "/api/admin/blog/articles/1").await;
    let data = resp.expect_ok();

    assert_eq!(data["cover_warning"].as_str(), Some("node_private"));
}

// ---- 阅读量去重 ----

#[tokio::test]
async fn view_count_increments_on_first_visit() {
    let app = create_test_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    let resp = get_with_visitor_cookie(&app, "/api/blog/articles/1", "visitor-1").await;
    resp.expect_ok();

    // 计数是异步的 —— 等一小会儿。
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;

    assert_eq!(article_view_count(&app, 1).await, 1);
}

#[tokio::test]
async fn view_count_deduplicates_same_visitor() {
    // 同一个 cookie 短时间内多次访问 —— 只计一次
    let app = create_test_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    for _ in 0..3 {
        get_with_visitor_cookie(&app, "/api/blog/articles/1", "visitor-1").await;
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }

    tokio::time::sleep(std::time::Duration::from_millis(400)).await;

    assert_eq!(
        article_view_count(&app, 1).await,
        1,
        "同一个访客 24 小时内只该计一次"
    );
}

#[tokio::test]
async fn view_count_counts_different_visitors_separately() {
    let app = create_test_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    get_with_visitor_cookie(&app, "/api/blog/articles/1", "visitor-1").await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    get_with_visitor_cookie(&app, "/api/blog/articles/1", "visitor-2").await;
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;

    assert_eq!(article_view_count(&app, 1).await, 2);
}

#[tokio::test]
async fn view_count_is_not_incremented_for_admin() {
    // 管理员访问不计数
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    let resp = auth_get(&app, &token, "/api/admin/blog/articles/1").await;
    resp.expect_ok();

    tokio::time::sleep(std::time::Duration::from_millis(400)).await;

    assert_eq!(article_view_count(&app, 1).await, 0, "管理员访问不该计数");
}

#[tokio::test]
async fn view_count_does_not_change_updated_at() {
    // 阅读量是计数器不是内容 —— 不该动 updated_at
    let app = create_test_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    let before: (String,) = sqlx::query_as("SELECT updated_at FROM article WHERE id = 1")
        .fetch_one(&app.pool)
        .await
        .unwrap();

    get_with_visitor_cookie(&app, "/api/blog/articles/1", "visitor-1").await;
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;

    let after: (String,) = sqlx::query_as("SELECT updated_at FROM article WHERE id = 1")
        .fetch_one(&app.pool)
        .await
        .unwrap();

    assert_eq!(before.0, after.0);
}

#[tokio::test]
async fn view_count_records_are_created() {
    let app = create_test_app().await;
    seed_articles(&app, &[SeedArticle::new(1, "文章", "a", "public")]).await;

    get_with_visitor_cookie(&app, "/api/blog/articles/1", "visitor-1").await;
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;

    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM post_view")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(count.0, 1);
}

#[tokio::test]
async fn view_count_not_incremented_for_missing_article() {
    let app = create_test_app().await;

    // 访问不存在的文章 —— 404，不该产生计数记录。
    let resp = get_with_visitor_cookie(&app, "/api/blog/articles/999", "visitor-1").await;
    assert_eq!(resp.status, axum::http::StatusCode::NOT_FOUND);

    tokio::time::sleep(std::time::Duration::from_millis(400)).await;

    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM post_view")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(count.0, 0);
}
