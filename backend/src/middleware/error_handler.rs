//! 错误转换中间件。
//!
//! 把 handler / service 返回的错误转成统一响应体，并补上 `request_id`。
//!
//! 放在最内层：业务代码只需要 `?` 往外抛，不用关心怎么组装响应。

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

use crate::middleware::request_id::extract_request_id;

/// 处理请求。
///
/// 这里只负责把请求 ID 记到任务局部变量里，
/// 让 `AppError` 转响应时能取到它。
pub async fn handle(request: Request, next: Next) -> Response {
    let request_id = extract_request_id(&request).map(str::to_string);

    let response = match request_id {
        Some(id) => crate::error::with_request_id(id, next.run(request)).await,
        None => next.run(request).await,
    };

    response
}
