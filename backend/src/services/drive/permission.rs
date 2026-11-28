//! 权限变更：单个节点与批量。
//!
//! 改权限后返回的 `effective_permission` **必须重算** ——
//! 生效权限是由祖先链推导出来的，改一个节点会影响它自己与所有子孙。
//! 每次返回都重新走一遍继承算法，不缓存。

use std::collections::HashSet;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::drive::{DriveNodeId, DrivePermission};
use crate::services::drive::{node_not_found, types::*, DriveService};

/// 批量权限设置的上限。
pub const MAX_BATCH_PERMISSION_NODES: usize = 200;

impl DriveService {
    /// 设置单个节点的权限。
    pub async fn set_permission(
        &self,
        id: DriveNodeId,
        permission: DrivePermission,
    ) -> AppResult<DriveNodeDetail> {
        let node = self.require_node(id).await?;
        self.require_mutable(&node)?;

        let updated = self.repo().set_permission(id, permission).await?;
        if !updated {
            return Err(node_not_found());
        }

        // 重新取详情 —— `effective_permission` 按继承算法重算。
        self.admin_detail(id).await
    }

    /// 批量设置权限。**原子**：任一节点不存在则整个请求失败。
    pub async fn set_permissions_batch(
        &self,
        ids: &[DriveNodeId],
        permission: DrivePermission,
    ) -> AppResult<BatchPermissionResult> {
        if ids.is_empty() || ids.len() > MAX_BATCH_PERMISSION_NODES {
            return Err(AppError::business_with(
                ErrorCode::ValidationFailed,
                "一次最多设置 200 个节点的权限",
            ));
        }

        // 重复 ID 拒绝 —— 让用户知道自己传错了，而不是静默去重
        let mut seen = HashSet::new();
        for id in ids {
            if !seen.insert(*id) {
                return Err(AppError::business_with(
                    ErrorCode::ValidationFailed,
                    "节点列表中存在重复的节点",
                ));
            }
        }

        // 先校验所有节点都存在且不是根节点，再统一更新。
        let mut nodes = Vec::with_capacity(ids.len());
        for id in ids {
            let node = self.repo().find(*id).await?.ok_or_else(node_not_found)?;

            if node.is_root() {
                return Err(AppError::business_with(
                    ErrorCode::RootNodeProtected,
                    "根目录不能执行该操作",
                ));
            }

            nodes.push(node);
        }

        let updated = self.repo().set_permissions_batch(ids, permission).await?;

        // 逐个取回更新后的生效权限 —— 同样要重算。
        let mut summaries = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(found) = self.repo().find_with_permission(*id).await? {
                summaries.push(PermissionSummary {
                    id: found.node.id,
                    name: found.node.name.clone(),
                    permission: found.node.permission,
                    effective_permission: found.effective_permission,
                });
            }
        }

        Ok(BatchPermissionResult {
            updated,
            permission,
            nodes: summaries,
        })
    }
}
