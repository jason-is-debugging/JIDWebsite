//! 文件上传。
//!
//! **流式处理** —— 分块写入临时文件，不把整个文件读进内存。
//! 两阶段写入：先写临时文件，成功后才 `rename` 成正式名，
//! 保证不会留下半截文件（临时文件由 `DriveTempFileGuard` 在 drop 时清理）。

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::drive::{DriveNodeId, DriveNodeKind, DrivePermission};
use crate::repositories::sqlx::NewDriveNode;
use crate::services::drive::{name_conflict, types::*, DriveService};
use crate::services::drive_upload::{DriveTempFileGuard, DriveUploadChunks};
use crate::services::{drive_name, drive_storage};

impl DriveService {
    /// 上传文件到指定目录。
    ///
    /// 顺序（契约后台 §1.5 边界 11）：**磁盘先、库后**。
    /// 磁盘成功而库失败 → 删掉刚写的磁盘文件（补偿）。
    ///
    /// 同名策略：拒绝（`50002`），不覆盖（B-15）。
    pub async fn upload_file(
        &self,
        parent_id: DriveNodeId,
        raw_filename: &str,
        chunks: &mut DriveUploadChunks<'_>,
    ) -> AppResult<DriveNodeDetail> {
        let parent = self.require_node(parent_id).await?;
        self.require_dir(&parent)?;

        // 文件名清洗 —— 扩展名被拒时在**写盘之前**就拒绝（契约后台 §1.5 边界 4）
        let clean = drive_name::clean_name(raw_filename, "文件名")?;
        drive_name::ensure_extension_allowed(&clean.extension)?;

        let path = drive_name::join_path(&parent.path, &clean.value);
        let abs = drive_storage::absolute_path(self.storage_dir(), &path)?;

        // 同级重名要在**写盘之前**拒绝（B-15：同名拒绝，不覆盖）。
        //
        // `fs::rename` 在 Unix 上会直接覆盖目标文件 —— 不先查的话，
        // 同名上传会把旧文件悄悄顶掉，管理员根本不知道。
        if tokio::fs::try_exists(&abs).await.unwrap_or(false) {
            return Err(name_conflict());
        }

        // 父目录必须存在（父目录是数据库里的目录，磁盘上可能没有 —— X1 不一致）。
        // 注意检查的是**父目录**，不是目标文件路径。
        let parent_abs = drive_storage::absolute_path(self.storage_dir(), &parent.path)?;
        if !tokio::fs::try_exists(&parent_abs).await.unwrap_or(false) {
            tokio::fs::create_dir_all(&parent_abs).await.map_err(|e| {
                tracing::error!(error = %e, path = %parent_abs.display(), "创建网盘父目录失败");
                AppError::business(ErrorCode::InternalError)
            })?;
        }

        // 两阶段写入：先写临时文件，成功后才 rename 成正式名。
        let mut temp = DriveTempFileGuard::new(abs.parent().unwrap_or(self.storage_dir()));
        let temp_target = temp.path().to_path_buf();

        let stored = crate::services::drive_upload::store_upload(
            chunks,
            &temp_target,
            self.max_upload_bytes,
        )
        .await?;

        if let Err(e) = tokio::fs::rename(&temp_target, &abs).await {
            tracing::error!(error = %e, to = %abs.display(), "重命名网盘文件失败");
            // 临时文件由守卫在 drop 时清理
            return Err(AppError::business(ErrorCode::InternalError));
        }

        // 已经是正式文件了，守卫不再管它。
        temp.disarm();

        let mime = drive_storage::mime_for_name(&clean.value);

        let new_node = NewDriveNode {
            parent_id: Some(parent_id),
            name: clean.value.clone(),
            kind: DriveNodeKind::File,
            path: path.clone(),
            size: stored.size as i64,
            mime: mime.clone(),
            // 新节点恒为继承 —— 需求 §4.3 明确"默认是继承，不是公开"
            permission: DrivePermission::Inherit,
            sort_order: 0,
        };

        let inserted = self.repo().insert(&new_node).await;
        let id = match inserted {
            Ok(Some(id)) => id,
            Ok(None) => {
                // 同级重名 —— 删掉刚写的磁盘文件（补偿），库里也不留行
                drive_storage::cleanup_file(&abs);
                return Err(name_conflict());
            }
            Err(e) => {
                drive_storage::cleanup_file(&abs);
                return Err(e);
            }
        };

        self.admin_detail(id).await
    }
}
