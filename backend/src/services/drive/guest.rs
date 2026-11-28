//! 访客侧读取。
//!
//! 可见性判定统一走 [`DriveService::require_guest_visible`]，
//! 不可见与不存在都返回 404 —— 不泄露资源存在性。

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::drive::{DriveNode, DriveNodeId, DriveNodeKind};
use crate::services::drive::{not_visible, types::*, DriveService};

impl DriveService {
    /// 访客目录树：返回某节点的可见子节点。
    ///
    /// 父节点不可见 → 404（与"不存在"表现一致）。
    ///
    /// `node.has_children` 是**真实**存在性（`children_flags` 口径）——
    /// 前端靠它区分「这个目录是空的」与「这个目录没有公开内容」。
    /// ⚠️ 不能用访客可见口径：剪枝后两者都为空，区分不出来。
    pub async fn guest_tree(&self, parent_id: DriveNodeId) -> AppResult<DriveTree> {
        let node = self.require_guest_visible(parent_id).await?;
        let items = self.repo().list_visible_children(parent_id).await?;
        let flags = self
            .repo()
            .visible_children_flags(&items.iter().map(|i| i.node.id).collect::<Vec<_>>())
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

    /// 访客目录内容列表。
    ///
    /// `node.has_children` 是**真实**存在性 —— 空态判定的依据。
    pub async fn guest_children(
        &self,
        id: DriveNodeId,
    ) -> AppResult<DriveChildren<DriveNodeBrief>> {
        let node = self.require_guest_visible(id).await?;
        self.require_dir(&node)?;

        let items = self.repo().list_visible_children(id).await?;
        let briefs = items
            .iter()
            .map(|i| DriveNodeBrief::from(&i.node))
            .collect();
        let has_children = self.repo().has_children(id).await?;

        Ok(DriveChildren {
            node: DriveTreeNode::new(&node, has_children),
            items: briefs,
        })
    }

    /// 访客节点详情：节点自身 + 祖先链 + 下载 / 预览地址。
    ///
    /// **不含权限字段** —— 访客不该知道某个节点"本来是私有的"。
    /// 但**含 `ancestors`** —— 祖先链是路径信息，不泄露权限状态。
    ///
    /// 可见性判定与 `/children` 共用 [`Self::require_guest_visible`]，
    /// 不另写一份判断逻辑。
    pub async fn guest_detail(&self, id: DriveNodeId) -> AppResult<GuestNodeDetail> {
        let node = self.require_guest_visible(id).await?;
        let ancestors = self.repo().ancestors(id).await?;

        let is_file = node.kind == DriveNodeKind::File;

        Ok(GuestNodeDetail {
            node: DriveNodeBrief::from(&node),
            ancestors,
            download_url: is_file.then(|| format!("/api/drive/files/{}/download", node.id)),
            content_url: is_file.then(|| format!("/api/drive/files/{}/content", node.id)),
        })
    }

    /// 访客读取文件（下载 / 内联预览共用）。
    ///
    /// 私有节点 → 404。磁盘上没有文件 → 404（不是 500）。
    pub async fn guest_open_file(&self, id: DriveNodeId) -> AppResult<GuestFile> {
        let node = self.require_guest_visible(id).await?;

        if node.kind != DriveNodeKind::File {
            return Err(AppError::business_with(
                ErrorCode::NodeTypeNotAllowed,
                "该操作不适用于此类型的节点",
            ));
        }

        let abs = crate::services::drive_storage::absolute_path(self.storage_dir(), &node.path)?;
        let file = crate::services::drive_storage::open_file(&abs).await?;

        // Content-Length 用磁盘上的实际大小，不用库里的 size ——
        // 库里可能是旧的（数据模型 X4 不一致）。
        let size = crate::services::drive_storage::file_size(&abs).await?;

        let mime = node
            .mime
            .clone()
            .or_else(|| crate::services::drive_storage::mime_for_name(&node.name))
            .unwrap_or_else(|| "application/octet-stream".to_string());

        Ok(GuestFile {
            file,
            size,
            mime,
            name: node.name.clone(),
        })
    }

    /// 取一个对访客可见的节点。不可见或不存在都返回 404。
    pub(crate) async fn require_guest_visible(&self, id: DriveNodeId) -> AppResult<DriveNode> {
        let found = self.repo().find_with_permission(id).await?;

        let Some(found) = found else {
            return Err(not_visible());
        };

        if !found.effective_permission.is_public() {
            return Err(not_visible());
        }

        Ok(found.node)
    }
}
