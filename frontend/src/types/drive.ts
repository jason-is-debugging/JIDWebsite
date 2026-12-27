/**
 * 网盘类型定义 —— 阶段二
 *
 * 依据：backend-lead 的《阶段二-云盘接口契约》§三 与《阶段二-云盘后台接口契约》§一
 *
 * **核心约束：访客侧与后台侧是两个独立的类型，不共用可选字段。**
 * 后台代码误用 `PublicDriveNode` 访问 `.permission` 会编译报错 —— 这才是类型区分的价值。
 */
import type { DriveNodeKind, EffectivePermission, Permission, PermissionSource } from './enums'

/**
 * 树里的**子项** —— 访客 / 后台同构
 *
 * 契约 §3.2：不含 size / mime / 权限字段 —— 树只用于导航。
 *
 * ## ⚠️ `hasChildren` 是「**访客可见**」口径
 *
 * 它描述的是「**该项自己**」在**访客视角下**还有没有可见子节点 ——
 * 不是「它所在的目录」，也不是「实际存在性」。
 *
 * | 目录实际情况 | `hasChildren` |
 * | --- | --- |
 * | 真的没有子节点 | `false` |
 * | 子节点**全是私有的**（剪枝后为空） | `false` ← ⚠️ 与"真的空"同值 |
 * | 有公开子节点 | `true` |
 *
 * ⚠️ **判定「这个目录是空的」还是「子节点全私有」不能靠它** ——
 *    要用 [`DriveTreeSelfNode.hasChildren`]（真实口径）。
 *
 * 空目录与文件的值都是 false，
 * 所以**判定节点类型必须读 `kind`**（设计决策 D21）。
 */
export interface DriveTreeNode {
  id: number
  parentId: number | null
  name: string
  kind: DriveNodeKind
  /** 访客**可见**口径：该项在访客视角下还有没有可见子节点 */
  hasChildren: boolean
  createdAt: string
  updatedAt: string
}

/**
 * 被展开的**那个节点本身** —— 响应里的 `node`
 *
 * ## ⚠️ `hasChildren` 是「**真实存在**」口径，与 [`DriveTreeNode.hasChildren`] 相反
 *
 * 它描述的是「这个目录**实际**有没有子节点」，**不考虑权限**。
 *
 * | 目录实际情况 | `node.hasChildren` | 前端应显示 |
 * | --- | --- | --- |
 * | 真的没有子节点 | `false` | 「这个目录是空的」 |
 * | 子节点**全是私有的** | `true` ← ⚠️ 与可见口径相反 | 「这个目录下没有可公开的内容」 |
 * | 有公开子节点 | `true` | 正常列表 |
 *
 * ⚠️ **后端只给布尔值，不给数量** —— 数量会泄露私有节点的存在与结构。
 *
 * ⚠️ **类型上刻意与 `DriveTreeNode` 分开** —— 两者 `hasChildren` 同名但口径相反，
 *    合用一个类型等于把这两个语义混进同一个字段，后人必踩坑。
 *
 * ⚠️ 后端的 `node` 载荷**不含** `created_at` / `updated_at`（只有 `items[]` 有）。
 */
export interface DriveTreeSelfNode {
  id: number
  parentId: number | null
  name: string
  kind: DriveNodeKind
  /** **真实**口径：这个节点实际有没有子节点（不考虑权限） */
  hasChildren: boolean
}

/**
 * 树接口的响应包装
 *
 * `node` 是被展开的那个节点本身（真实口径），
 * `items` 是它的直接子节点（可见口径）。
 */
export interface DriveTreeResponse {
  node: DriveTreeSelfNode
  items: DriveTreeNode[]
}

/**
 * 访客侧目录内容条目 —— 契约 §3.1 `DriveNodeBrief`
 *
 * ⚠️ **不含 permission 字段**（契约 B-28：访客侧不下发权限）。
 * 访客只需要知道「能看见」，下发了等于泄露「这个节点本来是私有的」。
 */
export interface PublicDriveNode {
  id: number
  parentId: number | null
  name: string
  kind: DriveNodeKind
  /** 字节数。目录恒为 0 */
  size: number
  /** MIME。目录为 null */
  mime: string | null
  createdAt: string
  updatedAt: string
}

/**
 * 后台侧节点 —— 契约 §3.1 `DriveNodeAdmin`
 *
 * 在访客侧字段基础上增加路径与**全部权限维度**。
 */
export interface DriveNodeAdmin extends PublicDriveNode {
  /** 完整相对路径。后台专用 */
  path: string
  /** 文件被文章 / 站点配置引用的次数（阶段四返回） */
  refCount?: number
  /** 文件下载次数（阶段四返回） */
  downloadCount?: number
  /** 自身标记：public / private / inherit */
  permission: Permission
  /** 实际生效：public / private */
  effectivePermission: EffectivePermission
  permissionSource: PermissionSource
  /** 生效来源节点。default 时为 null */
  permissionSourceNodeId: number | null
  permissionSourceNodeName: string | null
  /** 来源节点完整路径。default 时为 null */
  permissionSourcePath: string | null
  /** 祖先阻断者。自身标 public 但实际不生效时填那个 private 祖先 */
  blockedByNodeId: number | null
  blockedByNodeName: string | null
  blockedByNodePath: string | null
  sortOrder: number
}

/**
 * 节点详情 —— 契约 §3.4 `DriveNodeDetail`
 *
 * 在 DriveNodeAdmin 基础上增加祖先链与 URL。
 */
export interface DriveNodeDetail extends DriveNodeAdmin {
  /** 祖先链，从根到直接父节点，**不含自身**。根节点为空数组 */
  ancestors: DriveAncestor[]
  /** 下载地址。目录为 null */
  downloadUrl: string | null
  /** 内联预览地址。目录为 null */
  contentUrl: string | null
}

/**
 * 访客侧节点详情 —— 契约 §4.5
 *
 * 与后台详情的差异：**不含任何权限字段**，但**含 ancestors**。
 * 祖先链是路径信息，不泄露权限状态。
 */
export interface PublicDriveNodeDetail {
  node: PublicDriveNode
  ancestors: DriveAncestor[]
  downloadUrl: string | null
  contentUrl: string | null
}

/** 祖先链的一环 */
export interface DriveAncestor {
  id: number
  name: string
  path: string
}

/**
 * 目录内容列表的响应包装 —— 访客 / 后台**结构相同**，仅 items 元素类型不同
 *
 * ⚠️ `node` 用 [`DriveTreeSelfNode`] —— **真实口径**的 `hasChildren`，
 *    空态判定（「这个目录是空的」vs「没有可公开的内容」）就靠它。
 */
export interface DriveChildrenResponse<TItem> {
  node: DriveTreeSelfNode
  items: TItem[]
}

/* ---------------- 请求体 ---------------- */

/** 新建文件夹 —— 契约 §1.4 */
export interface CreateDriveFolderRequest {
  parentId: number
  name: string
}

/** 重命名 —— 契约 §1.6 */
export interface RenameDriveNodeRequest {
  name: string
}

/** 移动 —— 契约 §1.7 */
export interface MoveDriveNodeRequest {
  parentId: number
}

/** 设置单节点权限 —— 契约 §1.9 */
export interface SetDrivePermissionRequest {
  permission: Permission
}

/**
 * 批量设置权限 —— 契约 §1.10
 *
 * node_ids 长度 1 ~ 200 且不重复。含根节点 → 50005，整个请求失败。
 */
export interface BatchSetPermissionRequest {
  nodeIds: number[]
  permission: Permission
}

/* ---------------- 响应体 ---------------- */

/** 删除结果 —— 契约 §1.8 */
export interface DeleteDriveNodeResponse {
  deleted: boolean
  deletedNodes: number
  deletedFiles: number
  deletedDirs: number
  /** 释放的字节数 */
  freedBytes: number
}

/** 批量权限结果 —— 契约 §1.10 */
export interface BatchSetPermissionResponse {
  updated: number
  permission: Permission
  nodes: BatchPermissionNode[]
}

/** 批量权限结果的节点摘要 —— 只含必要字段 */
export interface BatchPermissionNode {
  id: number
  name: string
  permission: Permission
  effectivePermission: EffectivePermission
}
