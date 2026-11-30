//! 封面的地址解析。
//!
//! 契约：访客侧 §2.2 / 后台侧 §2.2 / 冲突记录 C-02。
//!
//! ⚠️ **存储层与接口层的 `cover_url` 是两回事**：
//!
//! | 层 | 字段 | 语义 |
//! | --- | --- | --- |
//! | 存储层 | `article.cover_url` | 管理员手填的**外部**图片地址。`cover_node_id` 有值时不生效 |
//! | 接口层 | `cover_url` | **算出来的**最终地址。`cover_node_id` 有值时是网盘地址，否则是手填的外部地址 |
//!
//! **静默降级**：节点不存在 / 不可见 / 磁盘文件丢失 → `cover_url = null`，
//! 但 **`cover_node_id` 保留原值**（不自动清空）。
//!
//! 保留原值的理由：节点可能被管理员"暂时"移走或改权限。
//! 自动清空等于擅自修改管理员的编辑意图，管理员回来发现封面引用没了会懵。

use crate::error::AppResult;
use crate::models::blog::CoverWarning;
use crate::repositories::sqlx::SqlxDriveRepository;

/// 封面解析结果。
#[derive(Debug, Clone)]
pub struct ResolvedCover {
    /// 最终可用的地址。不可用时为 `None`。
    pub cover_url: Option<String>,
    /// 封面节点 ID。**节点挂了也保留原值**。
    pub cover_node_id: Option<i64>,
    /// 异常提示。正常时为 `None`。
    pub warning: Option<CoverWarning>,
}

/// 解析文章封面。
///
/// `cover_node_id` 有值时：
/// - 节点存在 + 对访客可见 + 是文件 → `cover_url` = 网盘地址
/// - 节点不存在 → `cover_url = null`，`warning = node_missing`
/// - 节点不可见（私有目录） → `cover_url = null`，`warning = node_private`
/// - 节点是目录 → `cover_url = null`，`warning = node_missing`（目录没有可渲染地址）
///
/// `cover_node_id` 为空时：回落到存储层的外部地址（逃生舱）。
pub async fn resolve_article_cover(
    pool: &sqlx::SqlitePool,
    cover_node_id: Option<i64>,
    stored_cover_url: Option<&str>,
) -> AppResult<ResolvedCover> {
    resolve_cover(pool, cover_node_id, stored_cover_url).await
}

/// 解析分类封面。**分类没有外部地址逃生舱**（冲突记录 §四）。
pub async fn resolve_category_cover(
    pool: &sqlx::SqlitePool,
    cover_node_id: Option<i64>,
) -> AppResult<ResolvedCover> {
    resolve_cover(pool, cover_node_id, None).await
}

/// 封面的公共解析逻辑。分类与文章的区别只在"有没有外部地址兜底"。
async fn resolve_cover(
    pool: &sqlx::SqlitePool,
    cover_node_id: Option<i64>,
    fallback_url: Option<&str>,
) -> AppResult<ResolvedCover> {
    let Some(node_id) = cover_node_id else {
        // 没有节点引用 → 用存储层的外部地址（分类没有逃生舱，fallback 是 None）。
        return Ok(ResolvedCover {
            cover_url: fallback_url.map(|s| s.to_string()),
            cover_node_id: None,
            warning: None,
        });
    };

    let repo = SqlxDriveRepository::new(pool.clone());
    let found = repo.find_with_permission(node_id).await?;

    let Some(found) = found else {
        // 节点不存在 —— 静默降级，但保留 cover_node_id。
        return Ok(ResolvedCover {
            cover_url: None,
            cover_node_id: Some(node_id),
            warning: Some(CoverWarning::NodeMissing),
        });
    };

    if !found.effective_permission.is_public() {
        // 节点不可见 —— 访客拿不到这个文件。静默降级。
        return Ok(ResolvedCover {
            cover_url: None,
            cover_node_id: Some(node_id),
            warning: Some(CoverWarning::NodePrivate),
        });
    }

    if found.node.kind != crate::models::drive::DriveNodeKind::File {
        // 目录没有可渲染的地址。
        return Ok(ResolvedCover {
            cover_url: None,
            cover_node_id: Some(node_id),
            warning: Some(CoverWarning::NodeMissing),
        });
    }

    Ok(ResolvedCover {
        cover_url: Some(format!("/api/drive/files/{node_id}/content")),
        cover_node_id: Some(node_id),
        warning: None,
    })
}

/// 封面节点对应的磁盘文件是否还在。
///
/// **库里有节点但磁盘上没文件** —— 这种情况节点本身可见，
/// 但取内容会 404。前台表现为裂图，后台给出 `file_missing` 提示。
///
/// ⚠️ 磁盘检查会碰文件系统 —— **只在后台详情接口做**，
/// 访客侧列表不查磁盘（列表有几十上百篇文章，逐个 stat 太慢）。
pub async fn disk_file_missing(
    storage_dir: &std::path::Path,
    node_path: &str,
) -> bool {
    if node_path.is_empty() {
        return true;
    }

    let abs = crate::services::drive_storage::absolute_path(storage_dir, node_path);
    match abs {
        Ok(path) => !path.exists(),
        Err(_) => true,
    }
}
