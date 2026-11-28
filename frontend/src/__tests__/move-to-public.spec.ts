import { describe, it, expect, vi, beforeEach } from 'vitest'
import { mount, type VueWrapper } from '@vue/test-utils'
import { nextTick, type App } from 'vue'
import { createPinia } from 'pinia'
import DriveAdminView from '@/views/admin/DriveAdminView.vue'
import DriveAdminTable from '@/components/admin/DriveAdminTable.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { DriveNodeAdmin } from '@/types/drive'

/**
 * 「移到公开目录」—— 独立于「移动」的一步动作
 *
 * ## 曾经的 bug
 *
 * 权限面板警告区的「移到公开目录」与列表操作列的「移动」**共用同一个对话框**，
 * 而那个对话框的「目标目录」下拉里**只有「根目录」一项** ——
 * 于是：
 *
 * - 「移到公开目录」：要开一次对话框、点一次确定，才挪到根目录
 * - 「移动」：同样只能挪到根目录 —— **这个能力实际不可用**
 *
 * 契约 §1.7 的 `PUT /admin/drive/nodes/{id}/location` 只收 `parent_id`，
 * **后端能力是有的**（能移到任意目录），只是前端没做目标选择器。
 *
 * ## 现在的做法
 *
 * 拆成两个动作：
 *
 * | 入口 | 行为 |
 * | --- | --- |
 * | 权限面板警告区「移到公开目录」 | **直接**提交 `parent_id = 1`，不开对话框 |
 * | 列表操作列「移到公开目录」 | 同上 |
 * | 列表操作列「移动」 | 打开通用移动对话框，管理员自己挑目标目录 |
 */

/* ---------------- mock ---------------- */

const mockGetAdminChildren = vi.fn()
const mockGetAdminNode = vi.fn()
const mockGetAdminTree = vi.fn()
const mockMoveDriveNode = vi.fn()

vi.mock('@/api/driveAdmin', () => ({
  getAdminChildren: (...args: unknown[]) => mockGetAdminChildren(...args),
  getAdminNode: (...args: unknown[]) => mockGetAdminNode(...args),
  getAdminTree: (...args: unknown[]) => mockGetAdminTree(...args),
  setDrivePermission: vi.fn(),
  createDriveFolder: vi.fn(),
  renameDriveNode: vi.fn(),
  deleteDriveNode: vi.fn(),
  moveDriveNode: (...args: unknown[]) => mockMoveDriveNode(...args),
  batchSetPermission: vi.fn(),
}))

const mockRoute = { query: {} as Record<string, string | undefined> }

vi.mock('vue-router', () => ({
  useRoute: () => mockRoute,
  useRouter: () => ({ replace: vi.fn(), back: vi.fn() }),
}))

vi.mock('element-plus', async () => {
  const actual = await vi.importActual<Record<string, unknown>>('element-plus')
  return {
    ...actual,
    ElMessage: { success: vi.fn(), error: vi.fn(), warning: vi.fn(), info: vi.fn() },
  }
})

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
    permission: 'public',
    effectivePermission: 'private',
    permissionSource: 'self',
    permissionSourceNodeId: null,
    permissionSourceNodeName: null,
    permissionSourcePath: null,
    blockedByNodeId: 30,
    blockedByNodeName: 'private-stuff',
    blockedByNodePath: 'private-stuff',
    sortOrder: 0,
    createdAt: '',
    updatedAt: '',
    ...overrides,
  }
}

async function flush(): Promise<void> {
  await nextTick()
  await new Promise((r) => setTimeout(r, 60))
  await nextTick()
}

beforeEach(() => {
  vi.clearAllMocks()
  mockRoute.query = {}
  mockGetAdminChildren.mockResolvedValue({
    node: { id: 1, parentId: null, name: '根目录', kind: 'dir', hasChildren: true },
    items: [adminNode()],
  })
  mockGetAdminNode.mockResolvedValue({
    ...adminNode(),
    ancestors: [],
    downloadUrl: null,
    contentUrl: null,
  })
  mockGetAdminTree.mockResolvedValue({
    node: { id: 1, parentId: null, name: '根目录', kind: 'dir', hasChildren: false },
    items: [],
  })
  mockMoveDriveNode.mockResolvedValue(adminNode({ parentId: 1, path: 'secret.txt' }))
})

/* ---------------- 测试 ---------------- */

describe('「移到公开目录」—— 列表操作列', () => {
  it('点击后直接提交 parent_id = 1，**不开对话框**', async () => {
    const w = mount(DriveAdminTable, {
      props: {
        items: [adminNode()],
        selectedIds: [],
        currentDirId: 1,
      },
      global: { plugins: [{ install(app: App) { setupElementPlus(app) } }] },
    })

    // 找到「移到公开目录」按钮
    const btn = w.findAll('button').find((b) => b.text().includes('移到公开目录'))
    expect(btn).toBeDefined()

    await btn!.trigger('click')

    // 抛出的动作是「移到公开目录」这个**独立动作**
    const actionEvents = w.emitted('action')
    expect(actionEvents).toBeTruthy()
    const [node, action] = actionEvents![0] as [DriveNodeAdmin, string]
    expect(action).toBe('move-to-public')
    expect(node.id).toBe(12)
  })

  it('「移动」与「移到公开目录」是两个不同的动作', async () => {
    const w = mount(DriveAdminTable, {
      props: {
        items: [adminNode()],
        selectedIds: [],
        currentDirId: 1,
      },
      global: { plugins: [{ install(app: App) { setupElementPlus(app) } }] },
    })

    const moveBtn = w.findAll('button').find((b) => b.text().trim() === '移动')
    const publicBtn = w.findAll('button').find((b) => b.text().includes('移到公开目录'))
    expect(moveBtn).toBeDefined()
    expect(publicBtn).toBeDefined()

    await moveBtn!.trigger('click')
    await publicBtn!.trigger('click')

    const actions = (w.emitted('action') ?? []).map(
      (e) => (e as [DriveNodeAdmin, string])[1],
    )
    expect(actions).toContain('move')
    expect(actions).toContain('move-to-public')
  })

  it('根节点不能「移到公开目录」（它本来就在那儿）', async () => {
    const w = mount(DriveAdminTable, {
      props: {
        items: [adminNode({ id: 1, name: '根目录', kind: 'dir', path: '' })],
        selectedIds: [],
        currentDirId: 1,
      },
      global: { plugins: [{ install(app: App) { setupElementPlus(app) } }] },
    })

    const btn = w.findAll('button').find((b) => b.text().includes('移到公开目录'))
    expect(btn!.attributes('disabled')).toBeDefined()
  })
})

describe('「移到公开目录」—— 权限面板警告区', () => {
  it('面板发出的是 move-to-public 事件（不再复用 move-away）', async () => {
    const { default: PermissionPanel } = await import('@/components/admin/PermissionPanel.vue')

    const w = mount(PermissionPanel, {
      props: {
        detail: {
          ...adminNode(),
          ancestors: [],
          downloadUrl: null,
          contentUrl: null,
        },
        loading: false,
        saving: false,
      },
      global: { plugins: [{ install(app: App) { setupElementPlus(app) } }] },
    })

    const btn = w.findAll('button').find((b) => b.text().includes('移到公开目录'))
    expect(btn).toBeDefined()
    await btn!.trigger('click')

    // ⚠️ 事件名必须是 move-to-public —— 旧的 move-away 语义是「打开移动对话框」
    expect(w.emitted('move-to-public')).toBeTruthy()
    expect(w.emitted('move-away')).toBeUndefined()
  })
})

describe('「移到公开目录」—— 页面层落到接口', () => {
  it('点列表里的「移到公开目录」→ 一步提交 parent_id = 1，不开对话框', async () => {
    const w = mount(DriveAdminView, {
      global: {
        plugins: [createPinia(), { install(app: App) { setupElementPlus(app) } }],
      },
    })
    await flush()

    // 列表已渲染出那一行
    const rowBtn = w.findAll('button').find((b) => b.text().includes('移到公开目录'))
    expect(rowBtn).toBeDefined()

    await rowBtn!.trigger('click')
    await flush()

    // ⚠️ 一步到位：直接打了移动接口，parent_id = 1（根目录）
    expect(mockMoveDriveNode).toHaveBeenCalledTimes(1)
    const [id, body] = mockMoveDriveNode.mock.calls[0] as [number, { parentId: number }]
    expect(id).toBe(12)
    expect(body.parentId).toBe(1)

    // ⚠️ **没有打开移动对话框** —— 「移到公开目录」不该弹框
    const moveDialog = w.findAllComponents({ name: 'ElDialog' }).find((d) =>
      d.text().includes('移动节点'),
    )
    expect(moveDialog).toBeUndefined()
  })
})

/* 工具：让 VueWrapper 类型在 strict 模式下也能用 */
export type { VueWrapper }
