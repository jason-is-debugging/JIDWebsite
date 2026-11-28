import { describe, expect, it, vi, beforeEach } from 'vitest'
import { setActivePinia, createPinia } from 'pinia'
import { useDriveAdminMutations } from '@/composables/useDriveAdminMutations'
import type { DriveNodeAdmin } from '@/types/drive'

/**
 * 上传成功后的权限提示
 *
 * ## 曾经的 bug
 *
 * `notifyUpload` 无条件写「访客可见」：
 *
 * ```ts
 * message: `新文件权限为「继承」，当前继承自 /${parentPath}，访客可见。`
 * ```
 *
 * ⚠️ 新节点的**自身标记**恒为 `inherit`（契约 B-29），
 *    但**实际生效值由祖先链决定**（契约 §3.1）：
 *    传到私有目录下的文件，访客是**看不到**的。
 *
 *    管理员把文件传到私有目录 → 提示说「访客可见」→
 *    管理员以为公开了，访客那边却是 404。
 *
 *    契约 §3.1 明确「前端必须用 `effectivePermission` 判断访客可见性」，
 *    前端模块设计 §3.4 也写「前端直接读响应，不自己推断」。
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

/** ⚠️ `vi.mock` 会被提升到文件顶部 —— 工厂里不能引用普通顶层变量 */
const { mockInfo } = vi.hoisted(() => ({
  mockInfo: vi.fn(),
}))

vi.mock('element-plus', () => ({
  ElMessage: Object.assign(
    // ⚠️ ElMessage 既当函数用（`ElMessage({...})`）也当对象用（`ElMessage.success()`）
    mockInfo,
    {
      success: vi.fn(),
      warning: vi.fn(),
      error: vi.fn(),
      info: mockInfo,
    },
  ),
}))

/** 上传到公开目录下的新文件 */
function uploadedNode(effectivePermission: 'public' | 'private'): DriveNodeAdmin {
  return {
    id: 12,
    parentId: 10,
    name: 'cover.png',
    kind: 'file',
    size: 1024,
    mime: 'image/png',
    createdAt: '',
    updatedAt: '',
    path: 'media/images/cover.png',
    permission: 'inherit',
    effectivePermission,
    permissionSource: effectivePermission === 'public' ? 'inherited' : 'self',
    permissionSourceNodeId: 10,
    permissionSourceNodeName: 'images',
    permissionSourcePath: 'media/images',
    blockedByNodeId: effectivePermission === 'private' ? 3 : null,
    blockedByNodeName: effectivePermission === 'private' ? 'private-stuff' : null,
    blockedByNodePath: effectivePermission === 'private' ? 'private-stuff' : null,
    sortOrder: 0,
  }
}

beforeEach(() => {
  setActivePinia(createPinia())
  mockInfo.mockClear()
  mockGetAdminTree.mockReset()
})

describe('上传成功后的权限提示', () => {
  it('实际生效为 public → 说「访客可见」', () => {
    const mutations = useDriveAdminMutations()
    mutations.notifyUpload(uploadedNode('public'))

    expect(mockInfo).toHaveBeenCalledTimes(1)
    const arg = mockInfo.mock.calls[0]![0] as { message: string }
    expect(arg.message).toContain('访客可见')
    expect(arg.message).not.toContain('访客不可见')
  })

  it('实际生效为 private → 说「访客不可见」（不能无条件说可见）', () => {
    const mutations = useDriveAdminMutations()
    mutations.notifyUpload(uploadedNode('private'))

    expect(mockInfo).toHaveBeenCalledTimes(1)
    const arg = mockInfo.mock.calls[0]![0] as { message: string }
    expect(arg.message).toContain('访客不可见')
    expect(arg.message).not.toContain('访客可见，')
  })

  it('提示里带上继承来源路径', () => {
    const mutations = useDriveAdminMutations()
    mutations.notifyUpload(uploadedNode('public'))

    const arg = mockInfo.mock.calls[0]![0] as { message: string }
    expect(arg.message).toContain('/media/images')
  })
})
