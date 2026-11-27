//! 中间件。
//!
//! 顺序（契约 §四）：`request_id` → `logger` → `cors` → `body_limit` → `timeout` → 路由。
//! `origin_guard` 与 `auth` 在路由层按需挂载。

pub mod auth;
pub mod body_limit;
pub mod error_handler;
pub mod logging;
pub mod origin_guard;
pub mod request_id;
pub mod timeout;

use axum::http::HeaderName;

/// 请求 ID 响应头名。
pub const REQUEST_ID_HEADER: &str = "x-request-id";
/// 响应耗时响应头名。
pub const RESPONSE_TIME_HEADER: &str = "x-response-time-ms";
/// 会话 Cookie 名。
pub const SESSION_COOKIE: &str = "jid_session";

/// 请求 ID 头名的静态版本，供 `HeaderName::from_static` 使用。
pub const REQUEST_ID_HEADER_NAME: HeaderName = HeaderName::from_static(REQUEST_ID_HEADER);
/// 响应耗时头名的静态版本。
pub const RESPONSE_TIME_HEADER_NAME: HeaderName = HeaderName::from_static(RESPONSE_TIME_HEADER);
