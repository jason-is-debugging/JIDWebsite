//! 统一响应体。
//!
//! 成功响应：
//! `{ "code": 0, "message": "ok", "data": ... }`
//!
//! 失败响应多一个 `request_id` 字段（仅失败时出现），用于用户报障时定位日志。

use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};

/// 统一响应体。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiResponse<T> {
    /// 0 表示成功，非 0 见 `error::ErrorCode`。
    pub code: i32,
    /// 人类可读文案，成功时固定为 `ok`。
    pub message: String,
    /// 业务数据，失败时为 `null`。
    pub data: Option<T>,
}

impl<T: Serialize> IntoResponse for ApiResponse<T> {
    fn into_response(self) -> axum::response::Response {
        axum::Json(self).into_response()
    }
}

/// 成功响应。`data` 为 `None` 时序列化成 `null`。
impl<T> ApiResponse<T> {
    pub fn ok(data: T) -> Self {
        Self {
            code: 0,
            message: "ok".to_string(),
            data: Some(data),
        }
    }
}

/// 失败响应体。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiErrorResponse {
    pub code: i32,
    pub message: String,
    pub data: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ok_response_serializes_expected_shape() {
        let resp = ApiResponse::ok(serde_json::json!({"id": 1}));
        let json = serde_json::to_value(&resp).unwrap();

        assert_eq!(json["code"], 0);
        assert_eq!(json["message"], "ok");
        assert_eq!(json["data"]["id"], 1);
        // 成功响应不带 request_id，避免响应体膨胀
        assert!(json.get("request_id").is_none());
    }

    #[test]
    fn error_response_carries_request_id() {
        let resp = ApiErrorResponse {
            code: 20001,
            message: "请先登录".to_string(),
            data: None,
            request_id: Some("abc-123".to_string()),
        };
        let json = serde_json::to_value(&resp).unwrap();

        assert_eq!(json["code"], 20001);
        assert_eq!(json["data"], serde_json::Value::Null);
        assert_eq!(json["request_id"], "abc-123");
    }

    #[test]
    fn error_response_without_request_id_omits_field() {
        let resp = ApiErrorResponse {
            code: 10001,
            message: "缺少必要参数".to_string(),
            data: None,
            request_id: None,
        };
        let json = serde_json::to_value(&resp).unwrap();

        assert!(json.get("request_id").is_none());
    }
}
