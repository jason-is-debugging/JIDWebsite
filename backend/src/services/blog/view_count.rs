//! 阅读量计数。
//!
//! 契约：访客侧 §1.6 / 数据模型 §2.5 / 需求 §2.7。
//!
//! ⚠️ **异步计数，不阻塞响应**（契约 §1.6）——
//! 计数写失败**不影响详情页返回 200**，只记日志。
//!
//! 判定逻辑（数据模型 §2.5.3 的最终口径）：
//!
//! ```text
//! if 当前请求是管理员:            return          # 管理员访问不计数
//! if cookie_value 为空: cookie_value = 新生成一个并写回 Cookie
//! ip_hash    = sha256(salt + ':' + normalize_ip(raw_ip))[:16]
//! visitor_id = sha256(cookie_value + '|' + ip_hash_hex)
//! ① 时间窗内已有记录 → 不计数
//! ② 插入去重记录（主键冲突 = 并发重复，不重复计数）
//! ③ 累加 view_count
//! ```

use axum::http::HeaderMap;

use crate::error::AppResult;
use crate::repositories::sqlx::blog::views::ViewCountOutcome;
use crate::repositories::sqlx::blog::{
    generate_cookie_value, ip_hash, normalize_ip, visitor_hash,
};

use super::BlogService;

/// 访客去重 Cookie 的名字。
pub const VISITOR_COOKIE: &str = "post_view";

/// Cookie 的有效期（秒）。与阅读量去重时间窗一致（24 小时）。
pub const VISITOR_COOKIE_MAX_AGE: i64 = 60 * 60 * 24;

/// 计数请求的输入。
#[derive(Debug, Clone)]
pub struct ViewRequest {
    /// 请求头。
    pub headers: HeaderMap,
    /// 连接的对端 IP。
    pub peer_ip: Option<String>,
    /// 当前请求是不是管理员。
    pub is_admin: bool,
}

/// 计数的输出。
#[derive(Debug, Clone)]
pub struct ViewOutcome {
    /// 是否计数了。
    pub counted: bool,
    /// 需要写回的 Cookie（首次访问时新生成）。
    pub cookie_to_set: Option<String>,
}

/// 从请求头里取访客 cookie 值。
pub fn read_visitor_cookie(headers: &HeaderMap) -> Option<String> {
    let cookie_header = headers.get(axum::http::header::COOKIE)?;
    let raw = cookie_header.to_str().ok()?;
    crate::middleware::auth::parse_cookie(raw, VISITOR_COOKIE)
}

/// 取真实 IP。
///
/// ⚠️ **只信可信代理发来的 `X-Forwarded-For` 第一段**（数据模型 §2.5.2）。
///
/// 不采信 → 所有人共享代理 IP，去重完全失效；
/// 无脑采信 → 访客可以自己伪造刷量。两个极端都有害，所以要可信代理列表。
pub fn resolve_client_ip(
    headers: &HeaderMap,
    peer_ip: Option<&str>,
    trusted_proxies: &[String],
) -> Option<String> {
    // 只有当对端本身是可信代理时才读 `X-Forwarded-For`。
    let peer = peer_ip?;
    let peer_is_trusted = trusted_proxies.iter().any(|p| p == peer);

    if peer_is_trusted {
        if let Some(forwarded) = headers.get("x-forwarded-for") {
            if let Ok(value) = forwarded.to_str() {
                // 只取第一段 —— 后面的是代理链上更靠近源站的地址。
                if let Some(first) = value.split(',').next() {
                    let trimmed = first.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_string());
                    }
                }
            }
        }
    }

    Some(peer.to_string())
}

impl BlogService {
    /// 记一次阅读。**管理员不计数**。
    ///
    /// 返回是否计数了，以及需要写回的 cookie。
    pub async fn count_view(
        &self,
        article_id: i64,
        request: &ViewRequest,
    ) -> AppResult<ViewOutcome> {
        // ① 管理员访问不计数 —— 管理员看自己的文章不该把阅读量刷上去。
        if request.is_admin {
            return Ok(ViewOutcome {
                counted: false,
                cookie_to_set: None,
            });
        }

        // ② cookie 值为空 → 新生成一个并写回。
        let (cookie_value, cookie_to_set) = match read_visitor_cookie(&request.headers) {
            Some(value) => (value, None),
            None => {
                let generated = generate_cookie_value();
                (generated.clone(), Some(generated))
            }
        };

        // ③ 算访客哈希。
        let raw_ip = resolve_client_ip(
            &request.headers,
            request.peer_ip.as_deref(),
            self.trusted_proxies(),
        );
        let normalized = normalize_ip(raw_ip.as_deref().unwrap_or(""));
        let ip_hash_hex = ip_hash(self.visitor_salt(), &normalized);
        let hash = visitor_hash(&cookie_value, &ip_hash_hex);

        // ④ 计数。
        let outcome = self.repo().count_view(article_id, &hash).await?;

        Ok(ViewOutcome {
            counted: outcome == ViewCountOutcome::Counted,
            cookie_to_set,
        })
    }

    /// 异步计数。**失败只记日志，不影响响应**（契约 §1.6）。
    ///
    /// 用 `tokio::spawn` 把计数丢到后台任务里 —— 详情页不等它。
    pub fn spawn_view_count(self: &std::sync::Arc<Self>, article_id: i64, request: ViewRequest) {
        let service = std::sync::Arc::clone(self);
        tokio::spawn(async move {
            if let Err(e) = service.count_view(article_id, &request).await {
                // 计数失败不该让用户看到错误 —— 详情页已经返回 200 了。
                tracing::warn!(error = %e, article_id, "阅读量计数失败");
            }
        });
    }
}
