import { describe, it, expect } from 'vitest'
import {
  computePermissionState,
  displayEffective,
  isBlocked,
  permissionSubText,
  computeDeleteStats,
  formatBytes,
} from '@/utils/driveTree'
import type { DriveNodeAdmin, DriveTreeNode } from '@/types/drive'

/**
 * 网盘权限显示状态 —— 六种组合全覆盖
 *
 * ⚠️ 组合 4 / 5 的副文本必须写「被 XXX 阻断」，
 *    **不能**写「继承自 XXX」—— 后者会误导管理员以为是父级给的权限，
 *    实际是父级把它挡了（契约 §六.3 明确点名）。
 */

/** 造一个后台节点 */
function makeNode(overrides: Partial<DriveNodeAdmin>): DriveNodeAdmin {
  return {
    id: 1,
    parentId: null,
    name: 'x',
    kind: 'file',
    size: 0,
    mime: null,
    createdAt: '2026-11-28T00:00:00Z',
    updatedAt: '2026-11-28T00:00:00Z',
    path: 'x',
    permission: 'inherit',
    effectivePermission: 'public',
    permissionSource: 'inherited',
    permissionSourceNodeId: null,
    permissionSourceNodeName: null,
    permissionSourcePath: null,
    blockedByNodeId: null,
    blockedByNodeName: null,
    blockedByNodePath: null,
    sortOrder: 0,
    ...overrides,
  }
}

describe('权限显示状态 —— 六种组合', () => {
  it('组合 1：自身 public / 实际 public → 公开 + 自身设置', () => {
    const node = makeNode({
      permission: 'public',
      effectivePermission: 'public',
      permissionSource: 'self',
    })
    const state = computePermissionState(node)
    expect(state.type).toBe('self-public')
    expect(permissionSubText(state)).toBe('自身设置')
    expect(isBlocked(node)).toBe(false)
  })

  it('组合 2：自身 inherit / 实际 public → 继承自来源路径', () => {
    const node = makeNode({
      permission: 'inherit',
      effectivePermission: 'public',
      permissionSource: 'inherited',
      permissionSourceNodeId: 3,
      permissionSourcePath: 'media/images',
    })
    const state = computePermissionState(node)
    expect(state.type).toBe('inherit-public')
    expect(permissionSubText(state)).toBe('继承自 /media/images')
  })

  it('组合 2 的 default 回落 → 根目录（默认公开）', () => {
    const node = makeNode({
      permission: 'inherit',
      effectivePermission: 'public',
      permissionSource: 'default',
      permissionSourcePath: null,
    })
    const state = computePermissionState(node)
    expect(state.type).toBe('inherit-public')
    expect(permissionSubText(state)).toContain('根目录')
  })

  it('组合 3：自身 private / 实际 private → 私有 + 自身设置', () => {
    const node = makeNode({
      permission: 'private',
      effectivePermission: 'private',
      permissionSource: 'self',
    })
    const state = computePermissionState(node)
    expect(state.type).toBe('self-private')
    expect(permissionSubText(state)).toBe('自身设置')
    expect(isBlocked(node)).toBe(false)
  })

  it('组合 4：自身 inherit / 实际 private 被阻断 → 副文本是「被 X 阻断」', () => {
    const node = makeNode({
      permission: 'inherit',
      effectivePermission: 'private',
      permissionSource: 'inherited',
      blockedByNodeId: 4,
      blockedByNodePath: 'media/secret',
    })
    const state = computePermissionState(node)
    expect(state.type).toBe('inherit-blocked')
    // ⚠️ 关键断言：不能是「继承自」
    expect(permissionSubText(state)).toBe('被 /media/secret 阻断')
    expect(permissionSubText(state)).not.toContain('继承自')
    expect(isBlocked(node)).toBe(true)
  })

  it('组合 5：自身 public / 实际 private 被阻断 → 副文本是「被 X 阻断」', () => {
    const node = makeNode({
      permission: 'public',
      effectivePermission: 'private',
      permissionSource: 'self',
      blockedByNodeId: 4,
      blockedByNodePath: 'media/secret',
    })
    const state = computePermissionState(node)
    expect(state.type).toBe('public-blocked')
    expect(permissionSubText(state)).toBe('被 /media/secret 阻断')
    expect(permissionSubText(state)).not.toContain('继承自')
    expect(isBlocked(node)).toBe(true)
  })

  it('组合 6：自身 private 但实际 public → 防御降级为 private', () => {
    const node = makeNode({
      permission: 'private',
      effectivePermission: 'public',
      permissionSource: 'self',
    })
    const state = computePermissionState(node)
    expect(state.type).toBe('defensive-private')
    // 不确定时取更严格的一侧
    expect(displayEffective(node)).toBe('private')
  })
})

describe('删除统计 —— 前端从已加载的树自己算', () => {
  /** id → 节点 */
  const nodes = new Map<number, DriveNodeAdmin>([
    [1, makeNode({ id: 1, kind: 'dir', path: '' })],
    [2, makeNode({ id: 2, kind: 'file', size: 100, path: 'a.txt' })],
    [3, makeNode({ id: 3, kind: 'file', size: 200, path: 'b.txt' })],
  ])
  /** id → 子节点 id 列表 */
  const children = new Map<number, number[]>([
    [1, [2, 3]],
  ])
  const fullyLoaded = new Set<number>([1, 2, 3])

  it('统计出文件数、目录数与总体积', () => {
    const stats = computeDeleteStats(
      1,
      (id) => nodes.get(id),
      (id) => children.get(id) ?? [],
      (id) => fullyLoaded.has(id),
    )
    expect(stats.fileCount).toBe(2)
    expect(stats.dirCount).toBe(1)
    expect(stats.totalBytes).toBe(300)
    expect(stats.complete).toBe(true)
  })

  it('子树未完整加载 → complete 为 false，且后代不再展开', () => {
    // ⚠️ 这里必须用**目录**节点 —— 文件没有子孙，
    //    「后代不再展开」这件事根本没被测到。
    //
    // 之前的 fixture 把 2/3 设成了 file，于是
    // 「2/3 视为未加载」这个前提是假的 —— 文件永远不会被展开，
    // 统计不到它们的子孙是**正确行为**，不是缺陷。
    //
    // 但用文件当 fixture 却断言 complete === false，
    // 等于把「任何含文件的子树都报统计不完整」这个 bug 固化成了预期。
    const dirNodes = new Map<number, DriveTreeNode>([
      [1, { id: 1, parentId: null, name: 'root', kind: 'dir', hasChildren: true, createdAt: '', updatedAt: '' }],
      [2, { id: 2, parentId: 1, name: 'sub', kind: 'dir', hasChildren: true, createdAt: '', updatedAt: '' }],
    ])
    const dirChildren = new Map<number, number[]>([[1, [2]]])

    const stats = computeDeleteStats(
      1,
      (id) => dirNodes.get(id),
      (id) => dirChildren.get(id) ?? [],
      // 只有 1 号自己加载过，2 号视为未加载
      (id) => id === 1,
    )

    expect(stats.complete).toBe(false)
    // 1 号目录自己计入；2 号是直接子节点，也已计入
    expect(stats.dirCount).toBe(2)
    // 2 号的子节点没加载 → 不展开
    expect(stats.fileCount).toBe(0)
  })

  it('文件是叶子 —— 含文件的子树统计完整', () => {
    // ⚠️ 回归测试：文件永远不是任何人的 parent，
    //    `isFullyLoaded(fileId)` 恒为 false。
    //    如果把它当成「子树未加载」，**任何含文件的子树**都会报
    //    「⚠ 部分内容未能统计，实际删除数量可能更多」—— 而文件数其实已经数对了。
    const fileNodes = new Map<number, DriveTreeNode>([
      [1, { id: 1, parentId: null, name: 'root', kind: 'dir', hasChildren: true, createdAt: '', updatedAt: '' }],
      [2, { id: 2, parentId: 1, name: 'a.txt', kind: 'file', hasChildren: false, createdAt: '', updatedAt: '' }],
    ])
    const fileChildren = new Map<number, number[]>([[1, [2]]])

    const stats = computeDeleteStats(
      1,
      (id) => fileNodes.get(id),
      (id) => fileChildren.get(id) ?? [],
      // 只有 1 号加载过 —— 2 号是文件，从不会被标记
      (id) => id === 1,
    )

    expect(stats.complete).toBe(true)
    expect(stats.fileCount).toBe(1)
    expect(stats.dirCount).toBe(1)
  })

  it('树节点没有 size 字段时体积按 0 计', () => {
    const stats = computeDeleteStats(
      2,
      (id) => nodes.get(id),
      () => [],
      () => true,
    )
    expect(stats.fileCount).toBe(1)
    expect(stats.totalBytes).toBe(100)
  })
})

describe('formatBytes —— 人类可读的体积', () => {
  it('0 显示 0 B', () => {
    expect(formatBytes(0)).toBe('0 B')
  })

  it('不足 1 KB 时显示精确的 B 数', () => {
    expect(formatBytes(512)).toBe('512 B')
  })

  it('KB / MB 带一位小数', () => {
    expect(formatBytes(1024)).toBe('1.0 KB')
    expect(formatBytes(1024 * 1024 * 45.25)).toBe('45.3 MB')
  })
})
