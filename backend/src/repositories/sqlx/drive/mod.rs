//! 网盘节点的数据访问。
//!
//! 这一层只管读写，不含业务判断。
//!
//! **权限剪枝在 SQL 层完成**（项目基线：集合查询按角色过滤要在数据库层做）。
//! 剪枝靠递归 CTE 实现 —— SQL 见 [`cte`] 模块的注释。
//!
//! 按职责拆成几个子模块：
//!
//! | 模块 | 职责 |
//! | --- | --- |
//! | [`cte`] | 权限剪枝用的递归 CTE 与相关 SQL 常量 |
//! | [`queries`] | 读取：按 ID 取、列子节点、祖先链、子树统计 |
//! | [`mutations`] | 写入：新建、改名、移动、删除、改权限 |

use sqlx::SqlitePool;

use crate::error::AppResult;
use crate::models::drive::{
    DriveNode, DriveNodeId, DriveNodeKind, DrivePermission, EffectivePermission, PermissionSource,
};

mod cte;
mod flags;
mod mutations;
mod queries;
mod stage4_queries;

pub use mutations::NewDriveNode;
pub use queries::SubtreeStats;
pub use stage4_queries::{HomeFile, SearchHit, SearchRole};

/// 带生效权限的节点。仓储层输出的形态。
#[derive(Debug, Clone)]
pub struct DriveNodeWithPermission {
    pub node: DriveNode,
    /// 实际生效权限。
    pub effective_permission: EffectivePermission,
    /// 生效来源节点 ID。`default` 时为 `None`。
    pub permission_source_node_id: Option<DriveNodeId>,
    /// 阻断者节点 ID。自身标记不是 private 时才可能有值。
    pub blocked_by_node_id: Option<DriveNodeId>,
}

/// 权限计算的结果。含生效值、来源与阻断者。
#[derive(Debug, Clone)]
pub struct PermissionResolution {
    pub effective_permission: EffectivePermission,
    pub permission_source_node_id: Option<DriveNodeId>,
    pub blocked_by_node_id: Option<DriveNodeId>,
}

impl PermissionResolution {
    /// 生效来源的语义分类。
    ///
    /// 三态的判定依据（契约数据模型 §4.2）：
    ///
    /// - `self`：自身标记不是 `inherit`，且没有 private 祖先阻断。
    /// - `inherited`：生效值来自某个祖先。
    /// - `default`：全链都是 `inherit`，回落到默认公开。
    ///
    /// 注意「自身 `inherit` 但结果来自祖先阻断」这种情况 —— 它算 `inherited`，
    /// 但前端要显示"被 XX 阻断"（用 `blocked_by_*`），不能显示"继承自 XX"。
    pub fn source(&self, node_permission: DrivePermission) -> PermissionSource {
        // 自身标记不是 inherit 时，来源节点就是自己（除非被祖先 private 阻断）。
        if node_permission != DrivePermission::Inherit {
            return PermissionSource::SelfSource;
        }

        match self.permission_source_node_id {
            Some(_) => PermissionSource::Inherited,
            None => PermissionSource::Default,
        }
    }
}

/// 仓储实现。读写分离在 [`queries`] 与 [`mutations`] 两个子模块里。
pub struct SqlxDriveRepository {
    pub(crate) pool: SqlitePool,
}

impl SqlxDriveRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

/// 把数据库行映射成节点。
pub(crate) fn map_node(row: &sqlx::sqlite::SqliteRow) -> AppResult<DriveNode> {
    use crate::repositories::sqlx::{
        row_i64, row_opt_i64, row_opt_string, row_string, row_timestamp,
    };

    Ok(DriveNode {
        id: row_i64(row, "id")?,
        parent_id: row_opt_i64(row, "parent_id")?,
        name: row_string(row, "name")?,
        kind: DriveNodeKind::from_str_lossy(&row_string(row, "kind")?),
        path: row_string(row, "path")?,
        size: row_i64(row, "size")?,
        mime: row_opt_string(row, "mime")?,
        permission: DrivePermission::from_str_lossy(&row_string(row, "permission")?),
        sort_order: row_i64(row, "sort_order")? as i32,
        created_at: row_timestamp(row, "created_at")?,
        updated_at: row_timestamp(row, "updated_at")?,
    })
}

/// 把数据库行映射成"带权限的节点"。
pub(crate) fn map_node_with_permission(
    row: &sqlx::sqlite::SqliteRow,
) -> AppResult<DriveNodeWithPermission> {
    use crate::repositories::sqlx::{row_opt_i64, row_string};

    Ok(DriveNodeWithPermission {
        node: map_node(row)?,
        effective_permission: parse_effective(&row_string(row, "effective_permission")?),
        permission_source_node_id: row_opt_i64(row, "permission_source_node_id")?,
        blocked_by_node_id: row_opt_i64(row, "blocked_by_node_id")?,
    })
}

/// 批量映射。
pub(crate) fn map_nodes_with_permission(
    rows: &[sqlx::sqlite::SqliteRow],
) -> AppResult<Vec<DriveNodeWithPermission>> {
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        out.push(map_node_with_permission(r)?);
    }
    Ok(out)
}

/// 解析生效权限字符串。
pub(crate) fn parse_effective(value: &str) -> EffectivePermission {
    match value {
        "private" => EffectivePermission::Private,
        _ => EffectivePermission::Public,
    }
}

/// 判断 SQL 错误是否是唯一约束冲突。
pub(crate) fn is_unique_violation(err: &sqlx::Error) -> bool {
    match err {
        sqlx::Error::Database(db_err) => {
            let msg = db_err.message().to_lowercase();
            msg.contains("unique") || msg.contains("duplicate")
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_is_self_when_node_marks_itself() {
        let resolution = PermissionResolution {
            effective_permission: EffectivePermission::Public,
            permission_source_node_id: Some(7),
            blocked_by_node_id: None,
        };

        assert_eq!(
            resolution.source(DrivePermission::Public),
            PermissionSource::SelfSource
        );
        assert_eq!(
            resolution.source(DrivePermission::Private),
            PermissionSource::SelfSource
        );
    }

    #[test]
    fn source_is_inherited_when_ancestor_decides() {
        let resolution = PermissionResolution {
            effective_permission: EffectivePermission::Public,
            permission_source_node_id: Some(3),
            blocked_by_node_id: None,
        };

        assert_eq!(
            resolution.source(DrivePermission::Inherit),
            PermissionSource::Inherited
        );
    }

    #[test]
    fn source_is_default_when_whole_chain_inherits() {
        let resolution = PermissionResolution {
            effective_permission: EffectivePermission::Public,
            permission_source_node_id: None,
            blocked_by_node_id: None,
        };

        assert_eq!(
            resolution.source(DrivePermission::Inherit),
            PermissionSource::Default
        );
    }

    #[test]
    fn blocked_by_node_does_not_change_source_classification() {
        // 自身 inherit + 祖先 private 阻断 → 来源仍是 inherited，
        // 前端靠 blocked_by_* 显示"被 XX 阻断"
        let resolution = PermissionResolution {
            effective_permission: EffectivePermission::Private,
            permission_source_node_id: Some(3),
            blocked_by_node_id: Some(2),
        };

        assert_eq!(
            resolution.source(DrivePermission::Inherit),
            PermissionSource::Inherited
        );
    }

    #[test]
    fn effective_permission_parser_defaults_to_public() {
        assert_eq!(parse_effective("public"), EffectivePermission::Public);
        assert_eq!(parse_effective("private"), EffectivePermission::Private);
        // 未知值按公开处理 —— 解析失败不该意外把内容藏起来
        assert_eq!(parse_effective("garbage"), EffectivePermission::Public);
    }
}
