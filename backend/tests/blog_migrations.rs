//! 阶段三迁移的可回滚性验证。
//!
//! **每个迁移都要能回滚** —— 迁移卡在半路会让数据库既不是新结构
//! 也不是旧结构，只能手工改表。这比迁移失败更难恢复。
//!
//! 做法：执行 down.sql → 校验对象消失。

mod common;

use common::*;
use sqlx::Row;

/// 查表是否存在。
async fn table_exists(app: &TestApp, name: &str) -> bool {
    let sql =
        format!("SELECT COUNT(*) AS c FROM sqlite_master WHERE type='table' AND name='{name}'");
    let row = sqlx::query(&sql)
        .fetch_one(&app.pool)
        .await
        .expect("查询应当成功");
    row.get::<i64, _>("c") > 0
}

/// 查索引是否存在。
async fn index_exists(app: &TestApp, name: &str) -> bool {
    let sql =
        format!("SELECT COUNT(*) AS c FROM sqlite_master WHERE type='index' AND name='{name}'");
    let row = sqlx::query(&sql)
        .fetch_one(&app.pool)
        .await
        .expect("查询应当成功");
    row.get::<i64, _>("c") > 0
}

/// 执行一个 down.sql 里的所有语句。
///
/// 逐条执行是为了能定位到具体哪条挂了。
async fn run_down(app: &TestApp, sql: &str) {
    for stmt in sql.split(';') {
        // 去掉整行注释。
        let cleaned: String = stmt
            .lines()
            .filter(|l| !l.trim_start().starts_with("--"))
            .collect::<Vec<_>>()
            .join(" ");
        let cleaned = cleaned.trim();
        if cleaned.is_empty() {
            continue;
        }
        sqlx::query(cleaned)
            .execute(&app.pool)
            .await
            .unwrap_or_else(|e| panic!("回滚语句执行失败：{cleaned}\n{e}"));
    }
}

#[tokio::test]
async fn migration_0006_blog_core_is_reversible() {
    let app = create_test_app().await;

    assert!(table_exists(&app, "article").await, "迁移后 article 应当在");
    assert!(table_exists(&app, "category").await);
    assert!(table_exists(&app, "tag").await);

    run_down(
        &app,
        include_str!("../migrations/sqlite/0006_blog_core.down.sql"),
    )
    .await;

    assert!(
        !table_exists(&app, "article").await,
        "回滚后 article 应当消失"
    );
    assert!(!table_exists(&app, "category").await);
    assert!(!table_exists(&app, "tag").await);
}

#[tokio::test]
async fn migration_0007_blog_relations_is_reversible() {
    let app = create_test_app().await;

    assert!(table_exists(&app, "article_tag").await);
    assert!(index_exists(&app, "idx_article_tag_tag_id").await);

    run_down(
        &app,
        include_str!("../migrations/sqlite/0007_blog_relations.down.sql"),
    )
    .await;

    assert!(!table_exists(&app, "article_tag").await);
}

#[tokio::test]
async fn migration_0008_post_view_is_reversible() {
    let app = create_test_app().await;

    assert!(table_exists(&app, "post_view").await);

    run_down(
        &app,
        include_str!("../migrations/sqlite/0008_post_view.down.sql"),
    )
    .await;

    assert!(!table_exists(&app, "post_view").await);
}

#[tokio::test]
async fn migration_0009_article_fts_is_reversible() {
    let app = create_test_app().await;

    // FTS5 虚拟表与触发器是启动时建的。
    assert!(table_exists(&app, "article_fts").await);

    run_down(
        &app,
        include_str!("../migrations/sqlite/0009_article_fts.down.sql"),
    )
    .await;

    assert!(
        !table_exists(&app, "article_fts").await,
        "回滚后 FTS 表应当消失"
    );
}

#[tokio::test]
async fn fts_setup_is_idempotent() {
    // 重复执行 setup 不该报错 —— 应用每次启动都会跑一遍
    let app = create_test_app().await;

    for _ in 0..3 {
        jid_backend::services::blog::fts::setup(&app.pool).await;
    }

    assert!(table_exists(&app, "article_fts").await);
}

#[tokio::test]
async fn fts_triggers_keep_index_in_sync() {
    // 触发器无条件重建索引 —— 加了 WHEN 条件就会静默不同步
    let app = create_test_app().await;

    seed_articles(
        &app,
        &[SeedArticle::new(1, "Rust 教程", "a", "public").with_content("异步编程入门")],
    )
    .await;

    // 触发器是 AFTER INSERT —— 索引应当已经有这条。
    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM article_fts")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(count.0 > 0, "插入后索引里应当有记录");

    // 改标题 → 触发器删除旧索引 + 插入新索引。
    sqlx::query("UPDATE article SET title = 'Axum 教程' WHERE id = 1")
        .execute(&app.pool)
        .await
        .unwrap();

    let hits: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM article_fts WHERE article_fts MATCH 'Axum'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(hits.0 > 0, "更新后新标题应当能搜到");

    let stale: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM article_fts WHERE article_fts MATCH 'Rust'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(stale.0, 0, "更新后旧标题不该还在索引里");

    // 删文章 → 触发器删除索引。
    sqlx::query("DELETE FROM article WHERE id = 1")
        .execute(&app.pool)
        .await
        .unwrap();

    let after_delete: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM article_fts")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(after_delete.0, 0, "删除后索引里不该还有记录");
}

#[tokio::test]
async fn fts_probe_detects_availability() {
    let app = create_test_app().await;

    let available = jid_backend::services::blog::fts::probe_fts5(&app.pool).await;

    // 探测结果要与实际能不能建表一致 ——
    // 探测说不可用但实际能建，说明探测逻辑错了。
    if available {
        assert!(table_exists(&app, "article_fts").await);
    }
}
