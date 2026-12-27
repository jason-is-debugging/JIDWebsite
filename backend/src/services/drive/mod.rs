//! 网盘业务逻辑。
//!
//! **权限校验全部集中在这里**（项目硬约定）。
//! handler 只做参数解析与响应组装。
//!
//! 两条基线在这里落地：
//!
//! - **不可见资源按"不存在"处理** —— 私有节点对访客一律 404（`30002`），
//!   不返回 403，不泄露存在性。
//! - **集合查询在数据库层按角色过滤** —— 剪枝由仓储层的递归 CTE 完成。
//!
//! 按职责拆成几个子模块，每个都不超过 400 行：
//!
//! | 模块 | 职责 |
//! | --- | --- |
//! | [`guest`] | 访客侧读取（树、内容列表、详情、下载） |
//! | [`admin_read`] | 后台侧读取（树、内容列表、详情） |
//! | [`admin_write`] | 后台侧变更（建目录、改名、移动、删除） |
//! | [`permission`] | 权限变更（单个 / 批量） |
//! | [`upload`] | 文件上传 |
//! | [`types`] | 响应结构体 |

use std::path::PathBuf;

use sqlx::SqlitePool;

use crate::error::{AppError, AppResult, ErrorCode};
use crate::models::drive::{DriveNode, DriveNodeId, DriveNodeKind};
use crate::repositories::sqlx::SqlxDriveRepository;
use crate::services::drive_storage;
use crate::services::media_ref::MediaRefService;

mod admin_read;
mod admin_write;
mod guest;
mod permission;
pub mod stage4;
pub mod types;
mod upload;

pub use types::{
    BatchPermissionResult, DeleteResult, DriveChildren, DriveNodeAdmin, DriveNodeBrief,
    DriveNodeDetail, DriveTree, DriveTreeItem, DriveTreeNode, GuestFile, GuestNodeDetail,
    PermissionSummary,
};

/// 网盘业务。
#[derive(Clone)]
pub struct DriveService {
    pool: SqlitePool,
    storage_dir: PathBuf,
    /// 单文件大小上限（字节）。
    max_upload_bytes: usize,
    /// 媒体引用服务（删除保护、详情引用数、下载计数）。
    media_ref: MediaRefService,
}

impl DriveService {
    pub fn new(
        pool: SqlitePool,
        storage_dir: PathBuf,
        max_upload_bytes: usize,
        media_ref: MediaRefService,
    ) -> Self {
        Self {
            pool,
            storage_dir,
            max_upload_bytes,
            media_ref,
        }
    }

    /// 仓储实例。
    pub(crate) fn repo(&self) -> SqlxDriveRepository {
        SqlxDriveRepository::new(self.pool.clone())
    }

    /// 数据库连接池。跨域的读（比如站点配置的 Logo 解析）需要用。
    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// 存储根目录。
    pub(crate) fn storage_dir(&self) -> &PathBuf {
        &self.storage_dir
    }

    /// 单文件大小上限。
    pub fn max_upload_bytes(&self) -> usize {
        self.max_upload_bytes
    }

    /// 媒体引用服务。
    pub fn media_ref(&self) -> &MediaRefService {
        &self.media_ref
    }

    /// 确保根节点与存储根存在。启动时调用。
    pub async fn ensure_ready(&self) -> AppResult<DriveNodeId> {
        drive_storage::ensure_root(&self.storage_dir).await?;
        self.repo().ensure_root().await
    }

    // ---- 内部辅助 ----

    /// 取节点，不存在返回 404（后台语义）。
    pub(crate) async fn require_node(&self, id: DriveNodeId) -> AppResult<DriveNode> {
        self.repo().find(id).await?.ok_or_else(node_not_found)
    }

    /// 必须是目录。
    pub(crate) fn require_dir(&self, node: &DriveNode) -> AppResult<()> {
        if node.kind != DriveNodeKind::Dir {
            return Err(AppError::business_with(
                ErrorCode::NodeTypeNotAllowed,
                "该操作不适用于此类型的节点",
            ));
        }
        Ok(())
    }

    /// 根节点受保护：不可改名 / 移动 / 设权限 / 删除。
    pub(crate) fn require_mutable(&self, node: &DriveNode) -> AppResult<()> {
        if node.is_root() {
            return Err(AppError::business_with(
                ErrorCode::RootNodeProtected,
                "根目录不能执行该操作",
            ));
        }
        Ok(())
    }

    /// 取父节点的路径。根节点的父路径是空串。
    pub(crate) async fn parent_path(&self, node: &DriveNode) -> AppResult<String> {
        match node.parent_id {
            Some(pid) => Ok(self
                .repo()
                .find(pid)
                .await?
                .map(|p| p.path)
                .unwrap_or_default()),
            None => Ok(String::new()),
        }
    }
}

/// 统一的"不可见"错误。访客侧的私有资源与不存在的资源都走这里。
pub(crate) fn not_visible() -> AppError {
    AppError::business_with(ErrorCode::ResourceNotVisible, "文件或目录不存在")
}

/// 后台语义的"节点不存在"。
pub(crate) fn node_not_found() -> AppError {
    AppError::business_with(ErrorCode::NodeNotFound, "文件或目录不存在")
}

/// 同级重名。
pub(crate) fn name_conflict() -> AppError {
    AppError::business_with(ErrorCode::NameConflict, "同级目录下已存在同名文件或目录")
}
