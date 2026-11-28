import type { DriveNodeAdmin, DriveTreeNode } from '@/types/drive'
import type { EffectivePermission, Permission } from '@/types/enums'

/**
 * 网盘纯函数工具 —— 权限显示状态 + 删除统计
 *
 * 无 Vue 依赖，可直接单测。
 */

/**
 * 权限显示状态 —— 对应 UI 设计 §3.3.2 的六种组合
 *
 * ⚠️ 组合 4 / 5 的副文本必须写「被 XXX 阻断」，
 *    **不能**写「继承自 XXX」—— 后者会误导管理员以为是父级给的权限，
 *    实际是父级把它挡了（契约 §六.3 明确点名）。
 */
export type PermissionDisplayState =
  /** 组合 1：自身 public，实际 public */
  | { type: 'self-public'; label: '公开' }
  /** 组合 3：自身 private，实际 private */
  | { type: 'self-private'; label: '私有' }
  /** 组合 2：自身 inherit，实际 public，继承自某个祖先 */
  | { type: 'inherit-public'; sourcePath: string; sourceNodeId: number | null }
  /** 组合 4：自身 inherit，实际 private，被 private 祖先阻断 */
  | { type: 'inherit-blocked'; blockedPath: string; blockedNodeId: number | null }
  /** 组合 5：自身 public，实际 private，被 private 祖先阻断 */
  | { type: 'public-blocked'; blockedPath: string; blockedNodeId: number | null }
  /** 组合 6：自身 private 但实际 public —— 数学上不可能，防御性降级 */
  | { type: 'defensive-private' }

/** 默认公开时的兜底副文本 —— 对应契约 §3.1 的 `permission_source = 'default'` */
export const DEFAULT_SOURCE_TEXT = '根目录（默认公开）'

/**
 * 计算权限显示状态
 *
 * ⚠️ 不能只显示 permissionSource —— 组合 4/5 的 permissionSource 是 'inherited'，
 *    但真正该说的是「被 X 阻断」。
 */
export function computePermissionState(node: DriveNodeAdmin): PermissionDisplayState {
  const blocked = node.blockedByNodePath

  // 组合 6：自身 private 但实际 public —— 数学上不可能
  if (node.permission === 'private' && node.effectivePermission === 'public') {
    console.warn(
      '[permission] 契约与实现不一致：自身 private 但实际 public，按 private 降级显示',
      node,
    )
    return { type: 'defensive-private' }
  }

  // 组合 4 / 5：实际生效为 private 且有阻断者
  if (node.effectivePermission === 'private' && blocked !== null) {
    return node.permission === 'public'
      ? { type: 'public-blocked', blockedPath: blocked, blockedNodeId: node.blockedByNodeId }
      : { type: 'inherit-blocked', blockedPath: blocked, blockedNodeId: node.blockedByNodeId }
  }

  // 组合 2：继承且公开
  if (node.permission === 'inherit' && node.effectivePermission === 'public') {
    return {
      type: 'inherit-public',
      sourcePath: node.permissionSourcePath ?? DEFAULT_SOURCE_TEXT,
      sourceNodeId: node.permissionSourceNodeId,
    }
  }

  // 组合 1 / 3：自身设置
  return node.effectivePermission === 'public'
    ? { type: 'self-public', label: '公开' }
    : { type: 'self-private', label: '私有' }
}

/**
 * 实际生效的展示值
 *
 * ⚠️ **不确定时取更严格的一侧**（UI 决策 D18）：
 *   - 被祖先阻断 → 一律按 private 显示
 *   - 自身 private 但实际 public（组合 6，理论不可达）→ 也按 private 显示
 *   把实际公开显示成私有只是多点一下放开，把实际私有显示成公开是信息泄露。
 */
export function displayEffective(node: DriveNodeAdmin): EffectivePermission {
  const state = computePermissionState(node)
  switch (state.type) {
    case 'self-public':
    case 'inherit-public':
      return 'public'
    case 'self-private':
    case 'inherit-blocked':
    case 'public-blocked':
    case 'defensive-private':
      return 'private'
  }
}

/**
 * 该节点是否被祖先阻断
 *
 * 判断依据是 blockedByNodePath 有值 —— 契约保证「自身标 public 但实际不生效」时填那个 private 祖先。
 */
export function isBlocked(node: DriveNodeAdmin): boolean {
  return node.blockedByNodePath !== null && node.blockedByNodePath !== undefined
}

/**
 * 副文本 —— 面板与列表共用的说明文字
 *
 * @param state computePermissionState 的结果
 */
export function permissionSubText(state: PermissionDisplayState): string {
  switch (state.type) {
    case 'self-public':
    case 'self-private':
      return '自身设置'
    case 'inherit-public':
      return `继承自 /${state.sourcePath}`
    case 'inherit-blocked':
    case 'public-blocked':
      // ⚠️ 这里是「被 XXX 阻断」，不是「继承自 XXX」
      return `被 /${state.blockedPath} 阻断`
    case 'defensive-private':
      return '自身设置'
  }
}

/**
 * 三选一控件的选项说明 —— UI 设计 §3.3.3
 */
export const PERMISSION_OPTION_HINTS: Record<Permission, string> = {
  public: '无论上级如何，访客都能看到这个节点。',
  private: '访客看不到这个节点及其全部子内容。',
  inherit: '跟着上级目录走（当前继承自上级）。',
}

/**
 * 删除统计 —— 契约 B-34 决策 D：前端从已加载的树自己算
 */
export interface DeleteStats {
  /** 文件总数（不含目录自身） */
  fileCount: number
  /** 目录总数（含被删的那个） */
  dirCount: number
  /** 总体积（字节） */
  totalBytes: number
  /** 统计是否覆盖完整子树 */
  complete: boolean
}

/**
 * 统计待删除子树的规模
 *
 * ⚠️ **size 只在内容列表接口里有**（DriveNodeAdmin.size），
 *    树节点没有 size 字段（契约 §3.2 明确不带 size / mime）。
 *    所以：
 *    - **文件数是精确的**（每个文件节点数一个）
 *    - **总体积只是「已加载部分的体积」** —— 未加载过的文件按 0 计
 *
 * @param nodeId 待删除子树的根节点
 * @param getNode 取节点（树节点或内容列表条目）
 * @param getChildIds 取某节点的子节点 ID 列表
 * @param isFullyLoaded 某节点的子树是否已完整加载
 */
export function computeDeleteStats(
  nodeId: number,
  getNode: (id: number) => DriveNodeAdmin | DriveTreeNode | undefined,
  getChildIds: (id: number) => number[],
  isFullyLoaded: (id: number) => boolean,
): DeleteStats {
  const stats: DeleteStats = { fileCount: 0, dirCount: 0, totalBytes: 0, complete: true }
  const visited = new Set<number>()

  function walk(id: number): void {
    // 防御：脏数据导致的环
    if (visited.has(id)) return
    visited.add(id)

    const node = getNode(id)

    // 节点自身计入统计
    if (node) {
      if (node.kind === 'file') {
        stats.fileCount += 1
        // 只有内容列表条目有 size，树节点没有 —— 用 0 兜底
        stats.totalBytes += 'size' in node ? node.size : 0
      } else {
        stats.dirCount += 1
      }
    }

    // 子树未完整加载 → 统计不完整，后代不再展开
    //
    // ⚠️ **叶子节点必须直接返回，不能查 isFullyLoaded(id)**。
    //
    // `isFullyLoaded(id)` 的语义是「**id 的子节点列表**已加载」——
    // store 里是 `markLoaded(parentId, childIds)` 标记**父节点**。
    // 文件永远不是任何人的 parent，所以 `isFullyLoaded(fileId)` **恒为 false**。
    //
    // 直接拿它判每个节点 → **任何含文件的子树 complete 都是 false** →
    // 删除确认框每次都显示「⚠ 部分内容未能统计，实际删除数量可能更多」，
    // 而实际上文件数已经数对了。
    //
    // 叶子（文件 / 明确为空的目录）本来就没有子节点，
    // 「有没有加载完」对它没有意义。
    //
    // 目录则分两种：
    //   - `hasChildren === false` → 明确没有子节点 → 完整
    //   - 否则 → 必须已加载，否则 complete = false 且不展开
    //
    // ⚠️ `hasChildren` 只有树节点（`DriveTreeNode`）有；
    //    内容列表条目（`DriveNodeAdmin`）没有这个字段 → undefined，
    //    走「必须已加载」分支 —— 根节点正是这种情况，
    //    `ensureSubtreeLoaded` 已经把它的子节点加载并标记过了。
    const hasChildren = node && 'hasChildren' in node ? node.hasChildren : undefined
    const isLeaf = node ? node.kind === 'file' || hasChildren === false : true
    if (isLeaf) return

    if (!isFullyLoaded(id)) {
      stats.complete = false
      return
    }

    for (const childId of getChildIds(id)) walk(childId)
  }

  walk(nodeId)
  return stats
}

/**
 * 字节数 → 人类可读体积
 *
 * UI 设计 §3.7：自动单位 KB / MB / GB，1 位小数；
 * < 1 KB 显示「< 1 KB」；0 显示「0 B」。
 */
export function formatBytes(bytes: number): string {
  if (bytes <= 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let value = bytes
  let unitIndex = 0
  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024
    unitIndex += 1
  }
  if (unitIndex === 0) return `${value} ${units[0]}`
  if (value < 1) return '< 1 KB'
  return `${value.toFixed(1)} ${units[unitIndex]}`
}
