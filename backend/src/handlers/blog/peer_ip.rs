//! 访客 IP 的提取。
//!
//! 阅读量去重要用 IP 作为因子之一（数据模型 §2.5.2）。
//!
//! ⚠️ **拿不到 IP 不是错误** —— 测试用的 `Router` 直接 `oneshot`，
//! 没有 `ConnectInfo` 扩展；生产环境里反代后面也可能有各种原因拿不到。
//! 所以这里做成**总是成功**的提取器，拿不到就返回 `None`。

use std::net::SocketAddr;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;

use crate::error::AppError;

/// 对端 IP 的提取器。
///
/// 取 `ConnectInfo<SocketAddr>` 扩展 —— 服务端用
/// `into_make_service_with_connect_info` 注入（见 `lib.rs`）。
///
/// **扩展不存在时返回 `None`，不报错** —— 拿不到 IP 时计数逻辑会退化成
/// "所有人共享 `unknown`"，功能仍然正确。
#[derive(Debug, Clone)]
pub struct PeerIp(pub Option<String>);

impl PeerIp {
    /// IP 字符串。拿不到时返回 `unknown`。
    pub fn or_unknown(&self) -> &str {
        self.0.as_deref().unwrap_or("unknown")
    }
}

impl<S: Send + Sync> FromRequestParts<S> for PeerIp {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let ip = parts
            .extensions
            .get::<axum::extract::ConnectInfo<SocketAddr>>()
            .map(|ci| ci.0.ip().to_string());

        Ok(PeerIp(ip))
    }
}
