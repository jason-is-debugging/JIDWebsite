//! 后台侧读取。
//!
//! 后台树**不剪枝也不返回权限字段**（契约 B-33）——
//! 树只用于导航，权限信息在内容列表与详情里给。

use crate::error::AppResult;
use crate::models::drive::{DriveAncestor, DriveNodeId, PermissionSource};
use crate::repositories::sqlx::{DriveNodeWithPermission, PermissionResolution};
use crate::services::drive::{types::*, DriveService};

impl DriveService {
    /// 后台目录树（不剪枝）。
    pub async fn admin_tree(&self, parent_id: DriveNodeId) -> AppResult<DriveTree> {
        let node = self.require_node(parent_id).await?;
        let items = self.repo().list_all_children(parent_id).await?;
        let flags = self
            .repo()
            .children_flags(&items.iter().map(|i| i.node.id).collect::<Vec<_>>())
            .await?;
        let has_children = self.repo().has_children(parent_id).await?;

        Ok(DriveTree {
            node: DriveTreeNode::new(&node, has_children),
            items: items
                .iter()
                .map(|i| DriveTreeItem::from(i, flags.get(&i.node.id).copied().unwrap_or(false)))
                .collect(),
        })
    }

    /// 后台节点详情。
    pub async fn admin_detail(&self, id: DriveNodeId) -> AppResult<DriveNodeDetail> {
        let found = self
            .repo()
            .find_with_permission(id)
            .await?
            .ok_or_else(crate::services::drive::node_not_found)?;

        let ancestors = self.repo().ancestors(id).await?;
        let detail = self.build_detail(&found, ancestors).await?;

        Ok(detail)
    }

    /// 后台目录内容列表（不剪枝，含权限信息）。
    pub async fn admin_children(
        &self,
        id: DriveNodeId,
    ) -> AppResult<DriveChildren<DriveNodeAdmin>> {
        let node = self.require_node(id).await?;
        self.require_dir(&node)?;

        let items = self.repo().list_all_children(id).await?;
        let admins = self.build_admin_nodes(&items).await?;
        let has_children = self.repo().has_children(id).await?;

        Ok(DriveChildren {
            node: DriveTreeNode::new(&node, has_children),
            items: admins,
        })
    }

    /// 组装后台节点详情。
    async fn build_detail(
        &self,
        found: &DriveNodeWithPermission,
        ancestors: Vec<DriveAncestor>,
    ) -> AppResult<DriveNodeDetail> {
        let admin = self.build_admin_node(found).await?;

        Ok(DriveNodeDetail {
            id: admin.id,
            parent_id: admin.parent_id,
            name: admin.name,
            kind: admin.kind,
            path: admin.path,
            size: admin.size,
            mime: admin.mime,
            permission: admin.permission,
            effective_permission: admin.effective_permission,
            permission_source: admin.permission_source,
            permission_source_node_id: admin.permission_source_node_id,
            permission_source_node_name: admin.permission_source_node_name,
            permission_source_path: admin.permission_source_path,
            blocked_by_node_id: admin.blocked_by_node_id,
            blocked_by_node_name: admin.blocked_by_node_name,
            blocked_by_node_path: admin.blocked_by_node_path,
            sort_order: admin.sort_order,
            created_at: admin.created_at,
            updated_at: admin.updated_at,
            ancestors,
            download_url: admin.download_url,
            content_url: admin.content_url,
            ref_count: admin.ref_count,
            download_count: admin.download_count,
        })
    }

    /// 组装后台节点列表。
    async fn build_admin_nodes(
        &self,
        items: &[DriveNodeWithPermission],
    ) -> AppResult<Vec<DriveNodeAdmin>> {
        let mut out = Vec::with_capacity(items.len());
        for item in items {
            out.push(self.build_admin_node(item).await?);
        }
        Ok(out)
    }

    /// 组装单个后台节点。来源节点与阻断者的名字/路径要另外查。
    async fn build_admin_node(&self, found: &DriveNodeWithPermission) -> AppResult<DriveNodeAdmin> {
        let node = &found.node;

        let source = self.permission_source(found, node.permission).await?;

        let blocked = match found.blocked_by_node_id {
            Some(id) => self.node_ref(id).await?,
            None => None,
        };

        let is_file = node.kind == crate::models::drive::DriveNodeKind::File;
        let ref_count = if is_file {
            self.media_ref().count_for_node(node.id).await?
        } else {
            0
        };
        let download_count = if is_file {
            self.repo().download_count(node.id).await?
        } else {
            0
        };

        Ok(DriveNodeAdmin {
            id: node.id,
            parent_id: node.parent_id,
            name: node.name.clone(),
            kind: node.kind,
            path: node.path.clone(),
            size: node.size,
            mime: node.mime.clone(),
            permission: node.permission,
            effective_permission: found.effective_permission,
            permission_source: source.0,
            permission_source_node_id: source.1,
            permission_source_node_name: source.2,
            permission_source_path: source.3,
            blocked_by_node_id: blocked.as_ref().map(|n| n.id),
            blocked_by_node_name: blocked.as_ref().map(|n| n.name.clone()),
            blocked_by_node_path: blocked.as_ref().map(|n| n.path.clone()),
            sort_order: node.sort_order,
            created_at: node.created_at,
            updated_at: node.updated_at,
            download_url: is_file.then(|| format!("/api/drive/files/{}/download", node.id)),
            content_url: is_file.then(|| format!("/api/drive/files/{}/content", node.id)),
            ref_count,
            download_count,
        })
    }

    /// 解析生效来源节点。
    ///
    /// 返回 `(来源类型, 来源节点 ID, 来源节点名, 来源路径)`。
    /// `default` 时后三项都是 `None`。
    async fn permission_source(
        &self,
        found: &DriveNodeWithPermission,
        node_permission: crate::models::drive::DrivePermission,
    ) -> AppResult<(
        PermissionSource,
        Option<DriveNodeId>,
        Option<String>,
        Option<String>,
    )> {
        let resolution = PermissionResolution {
            effective_permission: found.effective_permission,
            permission_source_node_id: found.permission_source_node_id,
            blocked_by_node_id: found.blocked_by_node_id,
        };

        let source = resolution.source(node_permission);

        match source {
            PermissionSource::Default => Ok((source, None, None, None)),
            PermissionSource::SelfSource => {
                // 自身生效 —— 来源就是自己
                Ok((
                    source,
                    Some(found.node.id),
                    Some(found.node.name.clone()),
                    Some(found.node.path.clone()),
                ))
            }
            PermissionSource::Inherited => {
                let id = found.permission_source_node_id;
                match id {
                    Some(id) => {
                        let node = self.node_ref(id).await?;
                        Ok((
                            source,
                            Some(id),
                            node.as_ref().map(|n| n.name.clone()),
                            node.as_ref().map(|n| n.path.clone()),
                        ))
                    }
                    None => Ok((source, None, None, None)),
                }
            }
        }
    }

    /// 取一个节点的 ID / 名字 / 路径。
    async fn node_ref(&self, id: DriveNodeId) -> AppResult<Option<NodeRef>> {
        Ok(self.repo().find(id).await?.map(|n| NodeRef {
            id: n.id,
            name: n.name,
            path: n.path,
        }))
    }
}

/// 节点引用。
#[derive(Debug, Clone)]
pub(crate) struct NodeRef {
    pub id: DriveNodeId,
    pub name: String,
    pub path: String,
}
