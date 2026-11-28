import { describe, it, expect, vi, beforeEach } from 'vitest'
import { setActivePinia, createPinia } from 'pinia'
import { useDriveAdminStore } from '@/stores/driveAdmin'
import { useDriveAdminMutations } from '@/composables/useDriveAdminMutations'
import type { DriveNodeAdmin, DriveTreeNode } from '@/types/drive'

/**
 * 删除统计 —— 子树加载的可达性
 *
 * ## 为什么这个测试存在
 *
 * 管理员点删除时，统计必须覆盖**整棵**待删子树。
 * 树是懒加载的，没展开过的子树前端没有数据 → 统计会偏小。
 *
 * ⚠️ 两个真实缺陷都从这里出：
 *
 * 1. `ensureSubtreeLoaded` 原来查 `store.nodeOf(id)`，
 *    但管理员**从没展开过目录树**时，store 里根本没有这个节点
 *    （store 只装树接口返回的 items）→ `if (!node) return` 直接放弃
 *    → 子树从未加载 → 统计必然不完整，**文件数是 0**。
 *
 * 2. `DriveNodeAdmin`（内容列表条目）**没有 `hasChildren` 字段**，
 *    `DriveTreeNode`（树节点）才有。
 *    把 undefined 当成「没有子节点」会漏掉整棵子树。
 *
 * ⚠️ 这里**直接用真实的 composable**，不复刻逻辑 ——
 *    复刻版会因为改错地方而假绿。
 */

const mockGetAdminTree = vi.fn()
vi.mock('@/api/driveAdmin', () => ({
  getAdminTree: (...args: unknown[]) => mockGetAdminTree(...args),
  createDriveFolder: vi.fn(),
  renameDriveNode: vi.fn(),
  deleteDriveNode: vi.fn(),
  moveDriveNode: vi.fn(),
  setDrivePermission: vi.fn(),
  batchSetPermission: vi.fn(),
}))

vi.mock('element-plus', () => ({
  ElMessage: { success: vi.fn(), warning: vi.fn(), error: vi.fn() },
}))

function treeDir(id: number, parentId: number | null, name: string, hasChildren: boolean): DriveTreeNode {
  return { id, parentId, name, kind: 'dir', hasChildren, createdAt: '', updatedAt: '' }
}

function treeFile(id: number, parentId: number | null, name: string): DriveTreeNode {
  return { id, parentId, name, kind: 'file', hasChildren: false, createdAt: '', updatedAt: '' }
}

/** 内容列表条目 —— 注意：**没有 hasChildren 字段**（契约 §3.1） */
function listDir(id: number, parentId: number | null, name: string): DriveNodeAdmin {
  return {
    id,
    parentId,
    name,
    kind: 'dir',
    size: 0,
    mime: null,
    createdAt: '',
    updatedAt: '',
    path: name,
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
  } as unknown as DriveNodeAdmin
}

describe('删除统计 —— 子树加载的可达性', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    mockGetAdminTree.mockReset()
  })

  it('管理员没展开过目录树时，子树仍要被加载，统计才准', async () => {
    const store = useDriveAdminStore()
    // store 是空的 —— 管理员从没展开过树
    expect(store.nodeOf(2)).toBeUndefined()

    const mutations = useDriveAdminMutations()
    mutations.bindList([listDir(2, 1, 'media')])

    mockGetAdminTree.mockImplementation(async (parentId: number) => {
      if (parentId === 2) {
        return {
          node: { id: 2, parentId: 1, name: 'media', kind: 'dir' },
          items: [treeDir(4, 2, 'sub', true), treeFile(3, 2, 'a.png')],
        }
      }
      if (parentId === 4) {
        return {
          node: { id: 4, parentId: 2, name: 'sub', kind: 'dir' },
          items: [treeFile(5, 4, 'b.png')],
        }
      }
      return { node: { id: 1, parentId: null, name: '根', kind: 'dir' }, items: [] }
    })

    const stats = await mutations.statsFor(listDir(2, 1, 'media'))

    // media(2) + sub(4) 两个目录，a.png(3) + b.png(5) 两个文件
    expect(stats.fileCount).toBe(2)
    expect(stats.dirCount).toBe(2)
    expect(stats.complete).toBe(true)
  })

  it('内容列表节点没有 hasChildren 字段 —— 不能当成叶子', async () => {
    const mutations = useDriveAdminMutations()
    mutations.bindList([listDir(2, 1, 'media')])

    mockGetAdminTree.mockResolvedValue({
      node: { id: 2, parentId: 1, name: 'media', kind: 'dir' },
      items: [treeFile(3, 2, 'a.png')],
    })

    await mutations.statsFor(listDir(2, 1, 'media'))

    // 必须真的去请求了子树，而不是当成叶子直接返回
    expect(mockGetAdminTree).toHaveBeenCalledWith(2)
  })

  it('文件直接算 —— 不请求子树', async () => {
    const mutations = useDriveAdminMutations()
    mutations.bindList([])

    mockGetAdminTree.mockResolvedValue({
      node: { id: 1, parentId: null, name: '根', kind: 'dir' },
      items: [],
    })

    const fileNode = { ...listDir(3, 2, 'a.png'), kind: 'file' as const, size: 100 }
    const stats = await mutations.statsFor(fileNode)

    expect(stats.fileCount).toBe(1)
    expect(stats.totalBytes).toBe(100)
    expect(stats.complete).toBe(true)
    expect(mockGetAdminTree).not.toHaveBeenCalled()
  })
})
