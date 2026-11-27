//! 并发写站点配置的回归测试。
//!
//! **背景**：生产环境实测过 —— 20 个并发 `POST /api/admin/site-config/publish`
//! 有 12 个返回 503「数据库连接失败，请检查数据库服务」。管理员在两个标签页
//! 同时保存/发布就会触发。
//!
//! 两个根因：
//!
//! 1. **连接没开 WAL、busy_timeout 也不够** —— SQLite 默认 journal 模式下
//!    写者与读者互斥，并发写直接撞 `SQLITE_BUSY`。
//! 2. **`next_version` 是读-改-写** —— `SELECT MAX(version)` 与随后的
//!    `INSERT` 之间没有事务，两个并发请求读到同一个 max，
//!    都算出同一个版本号，后到的撞 `UNIQUE (status, version)` 约束。
//!
//! 这些测试在修复前会失败（503 或版本号重复），修复后必须全绿。
//!
//! **测试库用文件而不是 `:memory:`** —— 内存库每条连接是独立的库，
//! 连接池一开多条就连到不同的库，既测不出锁竞争也测不出版本号冲突。
//! `common::create_test_app()` 用的是临时文件库，行为与生产一致。

mod common;

use std::collections::HashSet;

use common::*;
use serde_json::json;

/// 一份合法的站点配置请求体。站点名带序号，便于分辨是哪个请求落库。
fn config_body(site_name: &str) -> serde_json::Value {
    json!({
        "site_name": site_name,
        "slogan": "并发写回归测试",
        "email": "jason@example.com",
        "social_links": [],
        "home": {
            "show_blog": true,
            "show_drive": true,
            "blog_count": 5,
            "drive_count": 5
        }
    })
}

/// N 个并发保存草稿，全部返回 200。
///
/// 修复前：并发写撞写锁，大量请求以 503「数据库连接失败」失败。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_save_draft_all_succeed() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    const N: usize = 25;

    let mut handles = Vec::with_capacity(N);
    for i in 0..N {
        let app = app.clone();
        let token = token.clone();
        handles.push(tokio::spawn(async move {
            put_with_token(
                &app,
                "/api/admin/site-config",
                &token,
                &config_body(&format!("站点 {i}")),
            )
            .await
        }));
    }

    let mut ok = 0usize;
    let mut failures = Vec::new();

    for (i, handle) in handles.into_iter().enumerate() {
        let resp = handle.await.expect("任务不该 panic");

        if resp.status == axum::http::StatusCode::OK {
            ok += 1;
        } else {
            failures.push(format!(
                "第 {i} 个：HTTP {} 错误码 {} —— {}",
                resp.status,
                resp.code(),
                resp.message()
            ));
        }
    }

    assert_eq!(
        ok,
        N,
        "{N} 个并发保存应当全部成功，实际成功 {ok} 个。失败明细：\n{}",
        failures.join("\n")
    );
}

/// N 个并发发布，全部成功，且最终版本号互不相同。
///
/// 修复前：版本号是"读-改-写"算出来的，两个并发请求会算出同一个版本，
/// 后到的撞唯一约束报 503；即便侥幸都插进去了也会有重复版本号。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_publish_all_succeed_with_distinct_versions() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    // 先存一份草稿，发布接口才有东西可发。
    let resp = put_with_token(&app, "/api/admin/site-config", &token, &config_body("初版")).await;
    assert_eq!(resp.status, axum::http::StatusCode::OK);

    const N: usize = 25;

    let mut handles = Vec::with_capacity(N);
    for _ in 0..N {
        let app = app.clone();
        let token = token.clone();
        handles.push(tokio::spawn(async move {
            post_with_token(&app, "/api/admin/site-config/publish", &token).await
        }));
    }

    let mut ok = 0usize;
    let mut failures = Vec::new();
    let mut versions = Vec::new();

    for (i, handle) in handles.into_iter().enumerate() {
        let resp = handle.await.expect("任务不该 panic");

        if resp.status == axum::http::StatusCode::OK {
            ok += 1;
            versions.push(resp.data_i64("version"));
        } else {
            failures.push(format!(
                "第 {i} 个：HTTP {} 错误码 {} —— {}",
                resp.status,
                resp.code(),
                resp.message()
            ));
        }
    }

    assert_eq!(
        ok,
        N,
        "{N} 个并发发布应当全部成功，实际成功 {ok} 个。失败明细：\n{}",
        failures.join("\n")
    );

    // 每个请求拿到的版本号都必须是不同的 —— 撞版本号是版本分配竞态的直接症状。
    let unique: HashSet<i64> = versions.iter().copied().collect();
    assert_eq!(
        unique.len(),
        N,
        "{N} 个并发发布应当拿到 {N} 个不同的版本号，实际只有 {} 个：{versions:?}",
        unique.len()
    );

    // 库里落下的 published 行数也应当正好是 N —— 不能有"发布成功但没落库"。
    assert_eq!(
        count_published_configs(&app).await,
        N as i64,
        "库里应当正好有 {N} 行已发布配置"
    );
}

/// 全新站点上 N 个并发首次保存草稿，库里只能有 1 行 draft。
///
/// 草稿是"固定最多一行"的设计。并发首次保存时，多个请求会同时发现
/// "没有草稿"，然后各自 INSERT 一行 —— 结果库里出现多行 draft，
/// `get_draft` 只认 version 最大的那一行，其余成了没人读的脏数据。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_first_save_creates_single_draft_row() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    const N: usize = 25;

    let mut handles = Vec::with_capacity(N);
    for i in 0..N {
        let app = app.clone();
        let token = token.clone();
        handles.push(tokio::spawn(async move {
            put_with_token(
                &app,
                "/api/admin/site-config",
                &token,
                &config_body(&format!("站点 {i}")),
            )
            .await
        }));
    }

    let mut ok = 0usize;
    let mut failures = Vec::new();

    for (i, handle) in handles.into_iter().enumerate() {
        let resp = handle.await.expect("任务不该 panic");

        if resp.status == axum::http::StatusCode::OK {
            ok += 1;
        } else {
            failures.push(format!(
                "第 {i} 个：HTTP {} 错误码 {} —— {}",
                resp.status,
                resp.code(),
                resp.message()
            ));
        }
    }

    assert_eq!(
        ok,
        N,
        "{N} 个并发首次保存应当全部成功，实际成功 {ok} 个。失败明细：\n{}",
        failures.join("\n")
    );

    assert_eq!(
        count_draft_configs(&app).await,
        1,
        "库里应当只有 1 行草稿（草稿固定最多一行）"
    );
}

/// 并发保存与发布混跑，两类写都不能失败。
///
/// 管理员在两个标签页同时"保存"和"发布"就是这种形态。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mixed_concurrent_save_and_publish_all_succeed() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    put_with_token(&app, "/api/admin/site-config", &token, &config_body("初版")).await;

    const N: usize = 24;

    let mut handles = Vec::with_capacity(N);
    for i in 0..N {
        let app = app.clone();
        let token = token.clone();
        handles.push(tokio::spawn(async move {
            if i % 2 == 0 {
                put_with_token(
                    &app,
                    "/api/admin/site-config",
                    &token,
                    &config_body(&format!("站点 {i}")),
                )
                .await
            } else {
                post_with_token(&app, "/api/admin/site-config/publish", &token).await
            }
        }));
    }

    let mut ok = 0usize;
    let mut failures = Vec::new();

    for (i, handle) in handles.into_iter().enumerate() {
        let resp = handle.await.expect("任务不该 panic");

        if resp.status == axum::http::StatusCode::OK {
            ok += 1;
        } else {
            failures.push(format!(
                "第 {i} 个：HTTP {} 错误码 {} —— {}",
                resp.status,
                resp.code(),
                resp.message()
            ));
        }
    }

    assert_eq!(
        ok,
        N,
        "{N} 个混合并发写应当全部成功，实际成功 {ok} 个。失败明细：\n{}",
        failures.join("\n")
    );

    // 草稿仍然只有一行 —— 混跑也不能把草稿写裂。
    assert_eq!(count_draft_configs(&app).await, 1, "库里应当只有 1 行草稿");
}

/// 并发写失败时，错误文案必须指向"数据库忙，可重试"，而不是"数据库连接失败"。
///
/// 「数据库连接失败，请检查数据库服务」会把运维引到连接串 / 网络 / 防火墙方向，
/// 而写锁冲突跟这些完全无关。前端也要靠这个语义提示用户重试。
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn busy_database_error_is_reported_as_retryable_not_connection_failure() {
    let app = create_test_app().await;
    let token = setup_admin(&app).await;

    const N: usize = 25;

    let mut handles = Vec::with_capacity(N);
    for i in 0..N {
        let app = app.clone();
        let token = token.clone();
        handles.push(tokio::spawn(async move {
            put_with_token(
                &app,
                "/api/admin/site-config",
                &token,
                &config_body(&format!("站点 {i}")),
            )
            .await
        }));
    }

    for handle in handles {
        let resp = handle.await.expect("任务不该 panic");

        if resp.status != axum::http::StatusCode::OK {
            // 失败时错误码不该是 60002（数据库连接失败）——
            // 那是"连不上库"，与写锁冲突是两回事。
            assert_ne!(
                resp.code(),
                60002,
                "写锁冲突不该报成「数据库连接失败」：{}",
                resp.message()
            );
            assert!(
                resp.message().contains("忙") || resp.message().contains("重试"),
                "错误文案应当提示重试，实际是：{}",
                resp.message()
            );
        }
    }
}
