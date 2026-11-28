//! 网盘领域模型。
//!
//! 分三层看：
//!
//! - [`DriveNode`]：数据库行还原出的节点，**不含**生效权限（那是算出来的）。
//! - [`EffectivePermission`]：算出来的实际生效值，只有两种可能。
//! - [`PermissionSource`]：生效来源，说明"这个结果是从哪来的"。

use chrono::{DateTime, Utc};
use serde::Serialize;

/// 网盘节点 ID。
pub type DriveNodeId = i64;

/// 节点类型。文件与目录同表，用它区分。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DriveNodeKind {
    File,
    Dir,
}

impl DriveNodeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            DriveNodeKind::File => "file",
            DriveNodeKind::Dir => "dir",
        }
    }

    /// 解析数据库里的字符串。未知值视为文件 —— 目录与文件的处理路径不同，
    /// 猜错方向时把未知值当文件更安全（不会误删一整棵子树）。
    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "dir" => DriveNodeKind::Dir,
            _ => DriveNodeKind::File,
        }
    }
}

/// 节点自身的权限标记。
///
/// 这是管理员**自己设的**值，不代表实际生效 —— 实际生效见 [`EffectivePermission`]。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DrivePermission {
    Public,
    Private,
    Inherit,
}

impl DrivePermission {
    pub fn as_str(self) -> &'static str {
        match self {
            DrivePermission::Public => "public",
            DrivePermission::Private => "private",
            DrivePermission::Inherit => "inherit",
        }
    }

    /// 解析请求里的字符串。非法值返回 `None`，由调用方报 `10002`。
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "public" => Some(DrivePermission::Public),
            "private" => Some(DrivePermission::Private),
            "inherit" => Some(DrivePermission::Inherit),
            _ => None,
        }
    }

    /// 解析数据库里的字符串。未知值视为继承（最宽松，不阻断可见性）。
    pub fn from_str_lossy(value: &str) -> Self {
        match value {
            "public" => DrivePermission::Public,
            "private" => DrivePermission::Private,
            _ => DrivePermission::Inherit,
        }
    }
}

/// 实际生效的权限。只有两种可能 —— `inherit` 不是一种生效状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EffectivePermission {
    Public,
    Private,
}

impl EffectivePermission {
    pub fn as_str(self) -> &'static str {
        match self {
            EffectivePermission::Public => "public",
            EffectivePermission::Private => "private",
        }
    }

    /// 是否对访客可见。
    pub fn is_public(self) -> bool {
        matches!(self, EffectivePermission::Public)
    }
}

/// 生效来源。
///
/// 三态对应三种"从哪来"：自己设的、继承祖先的、全链继承回落默认。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PermissionSource {
    /// 自身标记直接生效。
    #[serde(rename = "self")]
    SelfSource,
    /// 来自某个非 `inherit` 的祖先。
    Inherited,
    /// 全链都是 `inherit`，回落到默认公开。
    Default,
}

impl PermissionSource {
    pub fn as_str(self) -> &'static str {
        match self {
            PermissionSource::SelfSource => "self",
            PermissionSource::Inherited => "inherited",
            PermissionSource::Default => "default",
        }
    }
}

/// 网盘节点。数据库行还原后的形态。
#[derive(Debug, Clone)]
pub struct DriveNode {
    pub id: DriveNodeId,
    pub parent_id: Option<DriveNodeId>,
    pub name: String,
    pub kind: DriveNodeKind,
    /// 相对 `storage/drive/` 的路径，`/` 分隔。根节点为空字符串。
    pub path: String,
    pub size: i64,
    pub mime: Option<String>,
    /// 自身标记。
    pub permission: DrivePermission,
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl DriveNode {
    /// 是否是根节点。根节点不可删/改名/移动/设权限。
    pub fn is_root(&self) -> bool {
        self.parent_id.is_none()
    }

    /// 是否是目录。
    pub fn is_dir(&self) -> bool {
        matches!(self.kind, DriveNodeKind::Dir)
    }
}

/// 祖先节点摘要。用于面包屑展示。
#[derive(Debug, Clone, Serialize)]
pub struct DriveAncestor {
    pub id: DriveNodeId,
    pub name: String,
    pub path: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_kind_round_trips() {
        assert_eq!(
            DriveNodeKind::from_str_lossy(DriveNodeKind::Dir.as_str()),
            DriveNodeKind::Dir
        );
        assert_eq!(
            DriveNodeKind::from_str_lossy(DriveNodeKind::File.as_str()),
            DriveNodeKind::File
        );
    }

    #[test]
    fn unknown_node_kind_falls_back_to_file() {
        // 未知值不能当成目录 —— 目录路径会走递归删除，猜错会误删一整棵子树
        assert_eq!(
            DriveNodeKind::from_str_lossy("garbage"),
            DriveNodeKind::File
        );
    }

    #[test]
    fn permission_round_trips() {
        for p in [
            DrivePermission::Public,
            DrivePermission::Private,
            DrivePermission::Inherit,
        ] {
            assert_eq!(DrivePermission::parse(p.as_str()), Some(p));
            assert_eq!(DrivePermission::from_str_lossy(p.as_str()), p);
        }
    }

    #[test]
    fn permission_parse_rejects_unknown_value() {
        assert_eq!(DrivePermission::parse("open"), None);
        assert_eq!(DrivePermission::parse(""), None);
        assert_eq!(DrivePermission::parse("PUBLIC"), None);
    }

    #[test]
    fn unknown_permission_stored_value_falls_back_to_inherit() {
        // 脏数据不该让整棵树变成私有 —— 回落 inherit 最多是"公开"，
        // 回落 private 会误伤一大片内容
        assert_eq!(
            DrivePermission::from_str_lossy("garbage"),
            DrivePermission::Inherit
        );
    }

    #[test]
    fn effective_permission_public_is_visible() {
        assert!(EffectivePermission::Public.is_public());
        assert!(!EffectivePermission::Private.is_public());
    }
}
