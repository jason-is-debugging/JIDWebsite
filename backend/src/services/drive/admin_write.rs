//! 后台侧变更：建目录、改名、移动、删除。
//!
//! **磁盘与库的双写顺序**（契约后台 §1.4~§1.8）：
//!
//! - 建目录 / 改名 / 上传：**磁盘先、库后** —— 库失败时补偿删掉磁盘产物。
//! - 移动：**先改库（事务）、再改盘** —— 改盘失败可重试（幂等），
//!   改库失败则磁盘未动，无残留。
//! - 删除：**先删库、再删盘** —— 磁盘删失败会被巡检归为 X2 并报告，
//!   不会留下"库有盘无"的幽灵节点。

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::drive::{DriveNodeId, DriveNodeKind, DrivePermission};
use crate::repositories::sqlx::NewDriveNode;
use crate::services::drive::{name_conflict, node_not_found, types::*, DriveService};
use crate::services::media_ref::MediaRefService;
use crate::services::{drive_name, drive_storage};

impl DriveService {
    /// 新建文件夹。
    pub async fn create_dir(
        &self,
        parent_id: DriveNodeId,
        raw_name: &str,
    ) -> AppResult<DriveNodeDetail> {
        let parent = self.require_node(parent_id).await?;
        self.require_dir(&parent)?;

        let clean = drive_name::clean_name(raw_name, "目录名")?;
        let path = drive_name::join_path(&parent.path, &clean.value);

        // 磁盘先、库后。
        let abs = drive_storage::absolute_path(self.storage_dir(), &path)?;

        // 同级重名要在**建目录之前**发现。
        //
        // 顺序是"磁盘先、库后"（契约后台 §1.4 边界 4）——
        // 磁盘成功而库失败时要补偿删掉磁盘目录。
        // 但重名场景下 `create_dir` 会先失败（目录已存在），
        // 报错会变成 500 而不是 409。所以先查一次同名目录，
        // 把"重名"这个业务错误挡在建目录之前。
        if tokio::fs::try_exists(&abs).await.unwrap_or(false) {
            return Err(name_conflict());
        }

        drive_storage::create_dir(&abs).await?;

        let new_node = NewDriveNode {
            parent_id: Some(parent_id),
            name: clean.value.clone(),
            kind: DriveNodeKind::Dir,
            path: path.clone(),
            size: 0,
            mime: None,
            // 新节点恒为继承 —— 需求 §4.3 明确"默认是继承，不是公开"
            permission: DrivePermission::Inherit,
            sort_order: 0,
        };

        let inserted = self.repo().insert(&new_node).await;
        let id = match inserted {
            Ok(Some(id)) => id,
            Ok(None) => {
                // 同级重名：库写失败，补偿删掉刚建的磁盘目录
                drive_storage::cleanup_dir(&abs);
                return Err(name_conflict());
            }
            Err(e) => {
                drive_storage::cleanup_dir(&abs);
                return Err(e);
            }
        };

        self.admin_detail(id).await
    }

    /// 重命名。
    pub async fn rename(&self, id: DriveNodeId, raw_name: &str) -> AppResult<DriveNodeDetail> {
        let node = self.require_node(id).await?;
        self.require_mutable(&node)?;

        let clean = drive_name::clean_name(raw_name, "文件名")?;
        let parent_path = self.parent_path(&node).await?;
        let new_path = drive_name::join_path(&parent_path, &clean.value);

        // 磁盘先、库后。库失败回滚磁盘改名。
        let old_abs = drive_storage::absolute_path(self.storage_dir(), &node.path)?;
        let new_abs = drive_storage::absolute_path(self.storage_dir(), &new_path)?;

        // 同级重名要在**改磁盘之前**发现。
        //
        // 顺序是"磁盘先、库后"（磁盘成功而库失败时回滚磁盘），
        // 但重名场景下 `fs::rename` 在 Unix 上会**直接覆盖**目标，
        // 报错会变成"重命名成功"而不是 409 —— 而且原来的同名目录被吃掉了。
        // 所以先查一次目标路径，把"重名"这个业务错误挡在改磁盘之前。
        if old_abs != new_abs && tokio::fs::try_exists(&new_abs).await.unwrap_or(false) {
            return Err(name_conflict());
        }

        if old_abs != new_abs {
            drive_storage::rename(&old_abs, &new_abs).await?;
        }

        // 扩展名变了要重算 mime —— 契约后台 §1.6 边界 8。
        if node.kind == DriveNodeKind::File {
            let new_mime = drive_storage::mime_for_name(&clean.value);
            if new_mime != node.mime {
                self.repo().set_mime(id, new_mime).await?;
            }
        }

        let renamed = self.repo().rename(id, &clean.value, &new_path).await;
        match renamed {
            Ok(true) => {}
            Ok(false) => {
                // 同级重名 —— 回滚磁盘改名
                if old_abs != new_abs {
                    let _ = tokio::fs::rename(&new_abs, &old_abs).await;
                }
                return Err(name_conflict());
            }
            Err(e) => {
                if old_abs != new_abs {
                    let _ = tokio::fs::rename(&new_abs, &old_abs).await;
                }
                return Err(e);
            }
        }

        self.admin_detail(id).await
    }

    /// 移动。
    pub async fn move_node(
        &self,
        id: DriveNodeId,
        new_parent_id: DriveNodeId,
    ) -> AppResult<DriveNodeDetail> {
        let node = self.require_node(id).await?;
        self.require_mutable(&node)?;

        let target = self.require_node(new_parent_id).await?;
        self.require_dir(&target)?;

        // 目标是自己或自己的后代 → 拒绝
        if id == new_parent_id {
            return Err(AppError::business_with(
                ErrorCode::MoveIntoOwnDescendant,
                "不能把节点移动到它自己的子目录下",
            ));
        }

        if self.repo().is_descendant(id, new_parent_id).await? {
            return Err(AppError::business_with(
                ErrorCode::MoveIntoOwnDescendant,
                "不能把节点移动到它自己的子目录下",
            ));
        }

        let new_path = drive_name::join_path(&target.path, &node.name);

        // 顺序：先改库（事务），再改盘。
        // 改盘失败可以重试（幂等），改库失败则磁盘未动，无残留。
        let moved = self
            .repo()
            .move_subtree(id, new_parent_id, &new_path)
            .await?;

        if !moved {
            return Err(name_conflict());
        }

        let old_abs = drive_storage::absolute_path(self.storage_dir(), &node.path)?;
        let new_abs = drive_storage::absolute_path(self.storage_dir(), &new_path)?;

        if old_abs != new_abs && tokio::fs::try_exists(&old_abs).await.unwrap_or(false) {
            if let Err(e) = drive_storage::move_entry(&old_abs, &new_abs).await {
                tracing::error!(error = %e, "移动磁盘条目失败，已落库（巡检可修复）");
            }
        }

        self.admin_detail(id).await
    }

    /// 删除（递归）。
    ///
    /// `force = false`（默认）时，若节点或其子树被文章 / 站点配置引用，
    /// 拒绝删除并返回 `50008` + 引用数与标题；`force = true` 才允许强制删除。
    pub async fn delete(&self, id: DriveNodeId, force: bool) -> AppResult<DeleteResult> {
        let node = self.require_node(id).await?;
        self.require_mutable(&node)?;

        if let Some(blocking) = self
            .media_ref
            .check_delete(id, node.is_dir(), force)
            .await?
        {
            return Err(MediaRefService::delete_blocked_error(&blocking));
        }

        // 统计要在删之前查（契约后台 §1.8 边界 2）
        let stats = self.repo().subtree_stats(id).await?;

        // 顺序：先删库，再删盘。
        // 磁盘删失败 → 残留文件被巡检归为 X2 并报告，不会留下"库有盘无"的幽灵节点。
        let deleted = self.repo().delete(id).await?;
        if !deleted {
            return Err(node_not_found());
        }

        let abs = drive_storage::absolute_path(self.storage_dir(), &node.path)?;
        if tokio::fs::try_exists(&abs).await.unwrap_or(false) {
            if let Err(e) = drive_storage::remove(&abs, node.is_dir()).await {
                tracing::error!(error = %e, path = %abs.display(), "删除磁盘条目失败（巡检可修复）");
            }
        }

        Ok(DeleteResult {
            deleted: true,
            deleted_nodes: stats.total_nodes,
            deleted_files: stats.files,
            deleted_dirs: stats.dirs,
            freed_bytes: stats.bytes,
        })
    }
}
