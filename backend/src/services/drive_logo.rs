//! Logo / 头像的网盘节点解析。
//!
//! 契约（数据模型 §5.2 第 3 步、§2.6）：`site_config.logo_url` 在阶段二
//! 改为**计算值** —— 字段名与类型不变，但内容由「库里存的」变成
//! 「按优先级算出来的」：
//!
//! ```text
//! logo_node_id 有值 → 用 node_id 解析出的网盘文件地址
//! logo_node_id 为 null 且 logo_url 有值 → 用 logo_url
//! 两者都为空 → 前端显示文字 Logo（site_name 首字）
//! ```
//!
//! **校验**：`logo_node_id` 有值时必须校验该节点存在且对访客可见
//! （`effective_permission == 'public'`）。理由：Logo 要展示给所有访客，
//! 指向私有目录下的文件会让访客看到裂图。

use crate::error::{AppError, ErrorCode};
use crate::repositories::sqlx::SqlxDriveRepository;
use crate::services::drive::DriveService;

/// 解析 Logo / 头像的最终可用地址。
///
/// 返回 `(logo_url, avatar_url)`。
/// `node_id` 为 `None` 时回落到库里存的 `*_url`。
pub async fn resolve_asset_urls(
    drive: &DriveService,
    logo_node_id: Option<i64>,
    avatar_node_id: Option<i64>,
    stored_logo_url: Option<&str>,
    stored_avatar_url: Option<&str>,
) -> Result<(Option<String>, Option<String>), AppError> {
    let logo = resolve_one(drive, logo_node_id, stored_logo_url, "Logo").await?;
    let avatar = resolve_one(drive, avatar_node_id, stored_avatar_url, "头像").await?;

    Ok((logo, avatar))
}

/// 解析单个素材地址。
async fn resolve_one(
    drive: &DriveService,
    node_id: Option<i64>,
    stored_url: Option<&str>,
    label: &str,
) -> Result<Option<String>, AppError> {
    let Some(node_id) = node_id else {
        // 没有节点引用 —— 用库里存的地址（阶段一的配置行为不变）。
        return Ok(stored_url.map(|s| s.to_string()));
    };

    if node_id < 1 {
        return Err(invalid_node(label));
    }

    // 节点必须存在且对访客可见 —— 私有节点对游客是 404，
    // 这里用同样的语义：解析不出可用地址就报错，不返回半坏的 URL。
    let found = SqlxDriveRepository::new(drive.pool().clone())
        .find_with_permission(node_id)
        .await?;

    let Some(found) = found else {
        return Err(invalid_node(label));
    };

    if !found.effective_permission.is_public() {
        return Err(invalid_node(label));
    }

    // 只有文件能当 Logo —— 目录没有可渲染的地址。
    if found.node.kind != crate::models::drive::DriveNodeKind::File {
        return Err(invalid_node(label));
    }

    Ok(Some(format!("/api/drive/files/{}/content", node_id)))
}

/// 统一的"素材指向的节点不可用"错误。
fn invalid_node(label: &str) -> AppError {
    AppError::business_with(
        ErrorCode::ValidationFailed,
        format!("{label}指向的文件不存在或不可公开访问"),
    )
}
