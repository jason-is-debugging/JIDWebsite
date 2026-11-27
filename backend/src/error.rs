//! 统一错误类型与错误码。
//!
//! 错误码分段以 `agent_outputs/backend-lead/阶段一-接口设计.md` §1.6 为准：
//!
//! | 区间 | 含义 |
//! | --- | --- |
//! | `0` | 成功 |
//! | `1xxxx` | 通用 / 参数 |
//! | `2xxxx` | 认证与会话 |
//! | `3xxxx` | 权限 |
//! | `4xxxx` | 博客模块（阶段三） |
//! | `5xxxx` | 网盘模块（阶段二） |
//! | `6xxxx` | 配置与系统 |
//! | `7xxxx` | 管理员与初始化 |
//!
//! 阶段一只用到 1xxxx / 2xxxx / 3xxxx / 6xxxx / 7xxxx，其余为后续阶段预留。

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::response::ApiErrorResponse;

// 当前请求的 ID。
//
// 用任务局部变量传递：错误类型 `AppError` 本身不携带请求上下文，
// 但转成响应时要把 `request_id` 填进响应体（契约 §1.2）。
tokio::task_local! {
    static CURRENT_REQUEST_ID: String;
}

/// 在给定请求 ID 的作用域内执行 future。
pub async fn with_request_id<F: std::future::Future>(request_id: String, future: F) -> F::Output {
    CURRENT_REQUEST_ID.scope(request_id, future).await
}

/// 取当前请求 ID。
pub fn current_request_id() -> Option<String> {
    CURRENT_REQUEST_ID.try_with(|id| id.clone()).ok()
}

/// 业务错误码。数值即前端判断依据，不要随意改动已有取值。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    // ---- 1xxxx 通用 / 参数 ----
    /// 缺少必要参数。
    ParamMissing = 10001,
    /// 参数格式不正确。
    ParamInvalid = 10002,
    /// 输入内容不符合要求（语义校验失败）。
    ValidationFailed = 10003,
    /// 请求来源校验失败（CSRF）。
    CsrfRejected = 10004,
    /// 请求内容过大。
    PayloadTooLarge = 10005,
    /// 请求方法不被允许。
    MethodNotAllowed = 10006,
    /// 操作过于频繁。
    RateLimited = 10007,

    // ---- 2xxxx 认证与会话 ----
    /// 未携带令牌。
    Unauthenticated = 20001,
    /// 会话已过期。
    SessionExpired = 20002,
    /// 登录失败次数过多，账号被临时锁定。
    AccountLocked = 20003,
    /// 用户名或密码错误。不区分账号是否存在。
    InvalidCredentials = 20004,
    /// 登录凭证无效。
    TokenInvalid = 20005,

    // ---- 3xxxx 权限 ----
    /// 角色本身没有该操作权限。
    Forbidden = 30001,
    /// 资源不存在或不可见。对不可见资源返回这个码 + 404，不泄露存在性。
    ResourceNotVisible = 30002,

    // ---- 6xxxx 配置与系统 ----
    /// 服务端配置缺失或非法。
    ConfigInvalid = 60001,
    /// 数据库连接失败。
    DatabaseUnavailable = 60002,
    /// 服务器内部错误。
    InternalError = 60003,
    /// 前端资源未构建。
    StaticAssetMissing = 60004,

    // ---- 7xxxx 管理员与初始化 ----
    /// 站点已完成初始化。
    AlreadyInitialized = 70001,
    /// 站点尚未初始化。
    NotInitialized = 70002,
    /// 用户名已被占用。
    UsernameTaken = 70003,
}

impl ErrorCode {
    /// 错误码对应的 HTTP 状态码。
    ///
    /// 注意：资源不可见用 `30002` + 404，不用 403，避免泄露"这个资源存在"。
    pub fn status(self) -> StatusCode {
        match self {
            ErrorCode::ParamMissing | ErrorCode::ParamInvalid => StatusCode::BAD_REQUEST,
            ErrorCode::ValidationFailed => StatusCode::UNPROCESSABLE_ENTITY,
            ErrorCode::CsrfRejected => StatusCode::BAD_REQUEST,
            ErrorCode::PayloadTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            ErrorCode::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            ErrorCode::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            ErrorCode::Unauthenticated | ErrorCode::InvalidCredentials | ErrorCode::TokenInvalid => {
                StatusCode::UNAUTHORIZED
            }
            ErrorCode::SessionExpired => StatusCode::UNAUTHORIZED,
            ErrorCode::AccountLocked => StatusCode::TOO_MANY_REQUESTS,
            ErrorCode::Forbidden => StatusCode::FORBIDDEN,
            ErrorCode::ResourceNotVisible => StatusCode::NOT_FOUND,
            ErrorCode::ConfigInvalid | ErrorCode::InternalError => StatusCode::INTERNAL_SERVER_ERROR,
            ErrorCode::DatabaseUnavailable => StatusCode::SERVICE_UNAVAILABLE,
            ErrorCode::StaticAssetMissing => StatusCode::NOT_FOUND,
            ErrorCode::AlreadyInitialized | ErrorCode::NotInitialized | ErrorCode::UsernameTaken => {
                StatusCode::CONFLICT
            }
        }
    }

    /// 错误码的默认中文文案。
    pub fn default_message(self) -> &'static str {
        match self {
            ErrorCode::ParamMissing => "缺少必要参数",
            ErrorCode::ParamInvalid => "参数格式不正确",
            ErrorCode::ValidationFailed => "输入内容不符合要求",
            ErrorCode::CsrfRejected => "请求来源校验失败",
            ErrorCode::PayloadTooLarge => "请求内容过大",
            ErrorCode::MethodNotAllowed => "请求方法不被允许",
            ErrorCode::RateLimited => "操作过于频繁，请稍后再试",
            ErrorCode::Unauthenticated => "请先登录",
            ErrorCode::SessionExpired => "登录状态已失效，请重新登录",
            ErrorCode::AccountLocked => "登录失败次数过多，账号已被临时锁定",
            ErrorCode::InvalidCredentials => "用户名或密码错误",
            ErrorCode::TokenInvalid => "登录凭证无效，请重新登录",
            ErrorCode::Forbidden => "没有权限执行该操作",
            ErrorCode::ResourceNotVisible => "资源不存在或不可见",
            ErrorCode::ConfigInvalid => "服务端配置缺失或非法",
            ErrorCode::DatabaseUnavailable => "数据库连接失败，请检查数据库服务",
            ErrorCode::InternalError => "服务器内部错误，请稍后再试",
            ErrorCode::StaticAssetMissing => "前端资源未构建，请先执行前端构建",
            ErrorCode::AlreadyInitialized => "站点已完成初始化，无法重复执行",
            ErrorCode::NotInitialized => "站点尚未初始化，请先完成初始化",
            ErrorCode::UsernameTaken => "该用户名已被占用，请换一个",
        }
    }
}

/// 应用统一错误类型。
#[derive(Debug)]
pub enum AppError {
    /// 带明确错误码与文案的业务错误。
    Business {
        code: ErrorCode,
        message: String,
    },
    /// 数据库错误。原始错误写进日志，对外只给笼统文案。
    Database(sqlx::Error),
    /// 未预期的内部错误。
    Internal(String),
}

impl AppError {
    /// 构造业务错误，使用错误码的默认文案。
    pub fn business(code: ErrorCode) -> Self {
        AppError::Business {
            code,
            message: code.default_message().to_string(),
        }
    }

    /// 构造带自定义文案的业务错误。
    pub fn business_with(code: ErrorCode, message: impl Into<String>) -> Self {
        AppError::Business {
            code,
            message: message.into(),
        }
    }

    /// 取错误码。
    pub fn code(&self) -> ErrorCode {
        match self {
            AppError::Business { code, .. } => *code,
            AppError::Database(_) => ErrorCode::DatabaseUnavailable,
            AppError::Internal(_) => ErrorCode::InternalError,
        }
    }

    /// 对外的错误文案。内部错误不暴露细节。
    pub fn public_message(&self) -> String {
        match self {
            AppError::Business { message, .. } => message.clone(),
            AppError::Database(_) => ErrorCode::DatabaseUnavailable.default_message().to_string(),
            AppError::Internal(_) => ErrorCode::InternalError.default_message().to_string(),
        }
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::Business { message, .. } => write!(f, "{message}"),
            AppError::Database(e) => write!(f, "数据库错误：{e}"),
            AppError::Internal(m) => write!(f, "内部错误：{m}"),
        }
    }
}

impl std::error::Error for AppError {}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        AppError::Database(e)
    }
}

/// 失败响应体。字段与 `ApiResponse` 对齐，多一个仅失败时出现的 `request_id`。
#[derive(Debug, Serialize)]
pub struct ErrorBody {
    pub code: i32,
    pub message: String,
    pub data: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let code = self.code();
        let status = code.status();

        // 内部错误必须留痕，否则会被静默吞掉。
        if matches!(self, AppError::Database(_) | AppError::Internal(_)) {
            tracing::error!(error = %self, "请求处理失败");
        }

        let body = ApiErrorResponse {
            code: code as i32,
            message: self.public_message(),
            data: None,
            request_id: current_request_id(),
        };

        (status, axum::Json(body)).into_response()
    }
}

/// 业务错误的结果别名。
pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn business_error_keeps_code_and_message() {
        let err = AppError::business_with(ErrorCode::UsernameTaken, "该用户名已被占用，请换一个");
        assert_eq!(err.code(), ErrorCode::UsernameTaken);
        assert_eq!(err.to_string(), "该用户名已被占用，请换一个");
    }

    #[test]
    fn database_error_maps_to_database_unavailable() {
        let err = AppError::Database(sqlx::Error::RowNotFound);
        assert_eq!(err.code(), ErrorCode::DatabaseUnavailable);
    }

    #[test]
    fn internal_error_hides_details_from_public_message() {
        let err = AppError::Internal("连接串 postgres://user:pass@host/db".to_string());
        assert_eq!(err.public_message(), "服务器内部错误，请稍后再试");
        // 原始信息仍在 Display 里，进日志用
        assert!(err.to_string().contains("postgres://"));
    }

    #[test]
    fn three_401_codes_all_map_to_unauthorized() {
        assert_eq!(ErrorCode::Unauthenticated.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(ErrorCode::SessionExpired.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(ErrorCode::TokenInvalid.status(), StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn account_locked_is_429_not_401() {
        // 前端靠状态码区分"要跳登录页"和"留在登录页看倒计时"
        assert_eq!(ErrorCode::AccountLocked.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[test]
    fn invisible_resource_uses_404_not_403() {
        assert_eq!(
            ErrorCode::ResourceNotVisible.status(),
            StatusCode::NOT_FOUND
        );
        assert_ne!(
            ErrorCode::ResourceNotVisible.status(),
            StatusCode::FORBIDDEN
        );
    }

    #[test]
    fn validation_failed_is_422() {
        assert_eq!(
            ErrorCode::ValidationFailed.status(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }

    #[test]
    fn initialization_codes_are_conflicts() {
        assert_eq!(ErrorCode::AlreadyInitialized.status(), StatusCode::CONFLICT);
        assert_eq!(ErrorCode::NotInitialized.status(), StatusCode::CONFLICT);
        assert_eq!(ErrorCode::UsernameTaken.status(), StatusCode::CONFLICT);
    }
}
