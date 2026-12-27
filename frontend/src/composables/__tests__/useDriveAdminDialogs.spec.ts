import { describe, it, expect, vi, beforeEach } from 'vitest'
import { useDriveAdminDialogs } from '@/composables/useDriveAdminDialogs'
import { ApiCode, ApiError } from '@/types/common'
import type { DriveNodeAdmin } from '@/types/drive'
import type { Permission } from '@/types/enums'

/**
 * `useDriveAdminDialogs` —— 五个对话框的开关状态与提交逻辑
 *
 * ## 为什么单独测
 *
 * 这是一次**纯搬移**的重构（把 200 行从 `DriveAdminView.vue` 挪进 composable）。
 * 搬移最怕的就是「顺手改了点行为」——
 * 所以这里把五个对话框的**每一条行为**都钉住：
 *
 * | 对话框 | 钉住的行为 |
 * | --- | --- |
 * | 新建 / 重命名 | 模式切换、字段级错误不关对话框、提交后关闭 |
 * | 上传 | 开关 |
 * | 删除 | 统计加载中态、删除后回调 |
 * | 批量权限 | 空选中不开框、成功后关闭、节点列表 |
 * | 移动 | 提交目标目录 ID |
 *
 * ## ⚠️ 「纯搬移」的判据
 *
 * 把这个文件删掉、把逻辑搬回页面，**所有断言仍应成立** ——
 * 因为断言的是行为，不是实现位置。
 */

/* ---------------- 夹具 ---------------- */

function adminNode(overrides: Partial<DriveNodeAdmin> = {}): DriveNodeAdmin {
  return {
    id: 12,
    parentId: 1,
    name: 'secret.txt',
    kind: 'file',
    path: 'secret.txt',
    size: 1024,
    mime: 'text/plain',
    permission: 'inherit',
    effectivePermission: 'public',
    permissionSource: 'inherited',
    permissionSourceNodeId: 1,
    permissionSourceNodeName: '根目录',
    permissionSourcePath: '',
    blockedByNodeId: null,
    blockedByNodeName: null,
    blockedByNodePath: null,
    sortOrder: 0,
    createdAt: '',
    updatedAt: '',
    ...overrides,
  }
}

/** 造一个可控的 mutations 替身 */
function makeMutations() {
  return {
    bindList: vi.fn(),
    bindRefresh: vi.fn(),
    ensureSubtreeLoaded: vi.fn(),
    computeStats: vi.fn(),
    statsFor: vi.fn().mockResolvedValue({ fileCount: 3, dirCount: 1, totalBytes: 100, complete: true }),
    referencesFor: vi.fn().mockResolvedValue({ nodeId: 12, count: 0, references: [] }),
    createFolder: vi.fn().mockResolvedValue(undefined),
    rename: vi.fn().mockResolvedValue(undefined),
    savePermission: vi.fn().mockResolvedValue(undefined),
    saveBatchPermission: vi.fn().mockResolvedValue(undefined),
    move: vi.fn().mockResolvedValue(undefined),
    remove: vi.fn().mockImplementation(async (_id: number, _n: number | null, onRemoved: () => void) => {
      onRemoved()
    }),
    describeNameError: vi.fn((err: unknown) =>
      err instanceof ApiError && err.code === ApiCode.NAME_CONFLICT
        ? '同级目录下已存在同名文件或目录'
        : '操作失败，请稍后再试',
    ),
    notifyUpload: vi.fn(),
  }
}

/** 造一份 deps —— 全部用 getter，与页面层的接法一致 */
function makeDeps(overrides: Partial<Parameters<typeof useDriveAdminDialogs>[0]> = {}) {
  const mutations = makeMutations()
  const items = [adminNode({ id: 12 }), adminNode({ id: 13, name: 'b.txt' })]
  const deps = {
    mutations: mutations as unknown as Parameters<typeof useDriveAdminDialogs>[0]['mutations'],
    currentDirId: () => 1,
    currentDirPath: () => '',
    items: () => items,
    selectedIds: () => [12],
    detail: () => adminNode({ id: 99, name: 'panel-target' }),
    onDeleted: vi.fn(),
    onSelectionCleared: vi.fn(),
    ...overrides,
  }
  return { deps, mutations, items }
}

beforeEach(() => {
  vi.clearAllMocks()
})

/* ---------------- 测试 ---------------- */

describe('useDriveAdminDialogs —— 五个对话框的开关状态', () => {
  it('初始状态：五个对话框都关着', () => {
    const { deps } = makeDeps()
    const d = useDriveAdminDialogs(deps)

    expect(d.nameVisible.value).toBe(false)
    expect(d.uploadVisible.value).toBe(false)
    expect(d.deleteVisible.value).toBe(false)
    expect(d.batchVisible.value).toBe(false)
    expect(d.moveVisible.value).toBe(false)
  })

  it('openCreateDialog 打开新建模式、清掉旧的 target 与字段错误', () => {
    const { deps } = makeDeps()
    const d = useDriveAdminDialogs(deps)

    d.openRenameDialog(adminNode({ id: 7, name: 'old' }))
    d.nameFieldError.value = '上一轮的错'
    expect(d.nameVisible.value).toBe(true)
    expect(d.nameMode.value).toBe('rename')

    d.openCreateDialog()
    expect(d.nameVisible.value).toBe(true)
    expect(d.nameMode.value).toBe('create')
    expect(d.nameTarget.value).toBeNull()
    expect(d.nameFieldError.value).toBe('')
  })

  it('openBatchDialog 在没有选中时不打开（和搬移前一致）', () => {
    const { deps } = makeDeps({ selectedIds: () => [] })
    const d = useDriveAdminDialogs(deps)

    d.openBatchDialog()
    expect(d.batchVisible.value).toBe(false)
  })

  it('openBatchDialog 有选中时打开', () => {
    const { deps } = makeDeps()
    const d = useDriveAdminDialogs(deps)

    d.openBatchDialog()
    expect(d.batchVisible.value).toBe(true)
  })

  it('batchNodes 只列已选中的节点', () => {
    const { deps } = makeDeps({ selectedIds: () => [13] })
    const d = useDriveAdminDialogs(deps)

    expect(d.batchNodes.value).toHaveLength(1)
    expect(d.batchNodes.value[0].id).toBe(13)
  })
})

describe('useDriveAdminDialogs —— 提交行为', () => {
  it('新建：提交到当前目录，成功后关闭对话框', async () => {
    const { deps, mutations } = makeDeps()
    const d = useDriveAdminDialogs(deps)

    d.openCreateDialog()
    await d.handleNameSubmit('new-dir')

    expect(mutations.createFolder).toHaveBeenCalledWith(1, 'new-dir')
    expect(d.nameVisible.value).toBe(false)
  })

  it('重命名：提交目标节点的 ID', async () => {
    const { deps, mutations } = makeDeps()
    const d = useDriveAdminDialogs(deps)

    d.openRenameDialog(adminNode({ id: 7, name: 'old' }))
    await d.handleNameSubmit('new')

    expect(mutations.rename).toHaveBeenCalledWith(7, 'new')
  })

  it('重名时不关对话框，错误挂在字段上（用户输入不丢）', async () => {
    const { deps, mutations } = makeDeps()
    mutations.createFolder.mockRejectedValue(new ApiError(ApiCode.NAME_CONFLICT, '重名'))
    const d = useDriveAdminDialogs(deps)

    d.openCreateDialog()
    await d.handleNameSubmit('dup')

    expect(d.nameVisible.value).toBe(true)
    expect(d.nameFieldError.value).toBe('同级目录下已存在同名文件或目录')
  })

  it('删除：先统计再确认，确认后走删除并回调收尾', async () => {
    const { deps, mutations } = makeDeps()
    const d = useDriveAdminDialogs(deps)

    const node = adminNode({ id: 12 })
    await d.openDeleteDialog(node)

    expect(d.deleteVisible.value).toBe(true)
    expect(d.deleteCounting.value).toBe(false)
    expect(d.deleteStats.value?.fileCount).toBe(3)

    await d.handleDeleteConfirm()

    expect(mutations.remove).toHaveBeenCalledTimes(1)
    expect(deps.onDeleted).toHaveBeenCalledWith(node)
    expect(deps.onSelectionCleared).toHaveBeenCalled()
    expect(d.deleteVisible.value).toBe(false)
  })

  it('移动：提交管理员挑的目标目录 ID', async () => {
    const { deps, mutations } = makeDeps()
    const d = useDriveAdminDialogs(deps)

    d.openMoveDialog(adminNode({ id: 12 }))
    expect(d.moveVisible.value).toBe(true)

    await d.handleMoveSubmit(30)

    expect(mutations.move).toHaveBeenCalledWith(12, 30)
    expect(d.moveVisible.value).toBe(false)
  })

  it('「移到公开目录」：一步提交 parent_id = 1，**不开对话框**', async () => {
    const { deps, mutations } = makeDeps()
    const d = useDriveAdminDialogs(deps)

    await d.handleMoveToPublic(adminNode({ id: 12 }))

    expect(mutations.move).toHaveBeenCalledWith(12, 1)
    // ⚠️ 一步到位 —— 不该打开移动对话框
    expect(d.moveVisible.value).toBe(false)
  })

  it('保存权限：失败时也会复位 saving（按钮不会永久卡住）', async () => {
    const { deps, mutations } = makeDeps()
    mutations.savePermission.mockRejectedValue(new Error('网络断了'))
    const d = useDriveAdminDialogs(deps)

    await d.handleSavePermission('public' as Permission)

    expect(d.permissionSaving.value).toBe(false)
  })

  it('保存权限：没有目标节点时不发请求', async () => {
    const { deps, mutations } = makeDeps({ detail: () => null })
    const d = useDriveAdminDialogs(deps)

    await d.handleSavePermission('public' as Permission)

    expect(mutations.savePermission).not.toHaveBeenCalled()
  })

  it('批量设权限：提交选中的 ID 列表，成功后关闭对话框', async () => {
    const { deps, mutations } = makeDeps()
    const d = useDriveAdminDialogs(deps)

    d.openBatchDialog()
    await d.handleBatchSubmit('private' as Permission)

    expect(mutations.saveBatchPermission).toHaveBeenCalledWith([12], 'private')
    expect(d.batchVisible.value).toBe(false)
  })
})
