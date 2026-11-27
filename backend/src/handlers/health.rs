//! 健康检查接口。

use axum::extract::State;
use axum::response::IntoResponse;
use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::error::AppError;
use crate::response::ApiResponse;
use crate::state::AppState;

/// 服务启动时刻，用于算 uptime。
static START_TIME: std::sync::LazyLock<DateTime<Utc>> =
    std::sync::LazyLock::new(Utc::now);

/// 健康检查响应。
#[derive(Debug, Serialize)]
pub struct HealthData {
    /// `ok` / `degraded` / `down`。
    pub status: &'static str,
    pub version: &'static str,
    pub uptime_seconds: i64,
    pub database: DatabaseHealth,
    /// 是否已存在管理员账号。
    pub initialized: bool,
    pub server_time: DateTime<Utc>,
}

/// 数据库健康状况。
#[derive(Debug, Serialize)]
pub struct DatabaseHealth {
    pub connected: bool,
    pub latency_ms: u64,
}

/// `GET /api/health`
///
/// 数据库不可用时返回 503 + `60002`。
pub async fn health(State(state): State<AppState>) -> Result<impl IntoResponse, AppError> {
    let (connected, latency_ms) = crate::db::check_health(state.pool()).await;

    if !connected {
        return Err(AppError::business(
            crate::error::ErrorCode::DatabaseUnavailable,
        ));
    }

    // 初始化状态也要查一次，但查不到不该让健康检查整体失败。
    let initialized = state
        .setup_service()
        .status()
        .await
        .map(|s| s.initialized)
        .unwrap_or(false);

    let status = if latency_ms > 500 { "degraded" } else { "ok" };
    let uptime = (Utc::now() - *START_TIME).num_seconds().max(0);

    let data = HealthData {
        status,
        version: env!("CARGO_PKG_VERSION"),
        uptime_seconds: uptime,
        database: DatabaseHealth {
            connected,
            latency_ms,
        },
        initialized,
        server_time: Utc::now(),
    };

    Ok(ApiResponse::ok(data))
}
