import { describe, it, expect, vi, beforeEach } from 'vitest'
import { mount, type VueWrapper } from '@vue/test-utils'
import { nextTick, type App } from 'vue'
import { createPinia } from 'pinia'
import DriveAdminView from '@/views/admin/DriveAdminView.vue'
import { setupElementPlus } from '@/plugins/element-plus'

/**
 * 后台网盘管理页 —— 深链进入时的请求次数
 *
 * ## 曾经的 bug
 *
 * `onMounted` 里写的是：
 *
 * ```ts
 * if (Number.isInteger(id) && id > 0) currentDirId.value = id   // ← 触发 watch
 * await loadChildren(currentDirId.value)                        // ← 又调一次
 * ```
 *
 * ⚠️ `currentDirId` 是 `ref`，**给它赋新值会触发 `watch(currentDirId)`**，
 *    而 watch 里已经会 `loadChildren(id)`。
 *    于是深链（`/admin/drive?dir=5`）进来时，列表接口被调**两次**，
 *    两次都是同一个 id —— 白跑一轮请求 + 两次骨架屏闪烁。
 *
 * 访客侧 `DriveView` 没这个问题：它的 `currentDirId` 是 `computed`，
 * 由 `route.query` 派生，赋值给 computed 没有意义也不触发 watch。
 */

/* ---------------- mock ---------------- */

const mockGetAdminChildren = vi.fn()
const mockGetAdminNode = vi.fn()
const mockGetAdminTree = vi.fn()

vi.mock('@/api/driveAdmin', () => ({
  getAdminChildren: (...args: unknown[]) => mockGetAdminChildren(...args),
  getAdminNode: (...args: unknown[]) => mockGetAdminNode(...args),
  getAdminTree: (...args: unknown[]) => mockGetAdminTree(...args),
  setDrivePermission: vi.fn(),
  createDriveFolder: vi.fn(),
  renameDriveNode: vi.fn(),
  deleteDriveNode: vi.fn(),
  moveDriveNode: vi.fn(),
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

/** 等请求落地并让 Vue 完成渲染 */
async function flush(): Promise<void> {
  await nextTick()
  await new Promise((r) => setTimeout(r, 60))
  await nextTick()
  await new Promise((r) => setTimeout(r, 60))
  await nextTick()
}

function mountView(): VueWrapper {
  return mount(DriveAdminView, {
    global: {
      plugins: [createPinia(), { install(app: App) { setupElementPlus(app) } }],
    },
  })
}

beforeEach(() => {
  vi.clearAllMocks()
  mockRoute.query = {}
  mockGetAdminChildren.mockResolvedValue({
    node: { id: 1, parentId: null, name: '根目录', kind: 'dir', hasChildren: false },
    items: [],
  })
  mockGetAdminNode.mockResolvedValue({
    id: 1,
    parentId: null,
    name: '根目录',
    kind: 'dir',
    path: '',
    size: 0,
    mime: null,
    permission: 'inherit',
    effectivePermission: 'public',
    permissionSource: 'default',
    permissionSourceNodeId: null,
    permissionSourceNodeName: null,
    permissionSourcePath: null,
    blockedByNodeId: null,
    blockedByNodeName: null,
    blockedByNodePath: null,
    sortOrder: 0,
    createdAt: '',
    updatedAt: '',
    ancestors: [],
    downloadUrl: null,
    contentUrl: null,
  })
  mockGetAdminTree.mockResolvedValue({
    node: { id: 1, parentId: null, name: '根目录', kind: 'dir', hasChildren: false },
    items: [],
  })
})

/* ---------------- 测试 ---------------- */

describe('后台网盘管理页 —— 深链进入', () => {
  it('带 ?dir= 深链进入时，列表接口只调一次', async () => {
    mockRoute.query = { dir: '5' }

    mountView()
    await flush()

    // ⚠️ 曾经的实现是 2 次（onMounted 直接调 + watch 触发）
    expect(mockGetAdminChildren.mock.calls.length).toBe(1)
    expect(mockGetAdminChildren).toHaveBeenCalledWith(5)
  })

  it('不带 query 时，列表接口只调一次', async () => {
    mountView()
    await flush()

    expect(mockGetAdminChildren.mock.calls.length).toBe(1)
    expect(mockGetAdminChildren).toHaveBeenCalledWith(1)
  })

  it('query 里的 id 非法时回落到根目录，且只调一次', async () => {
    mockRoute.query = { dir: 'abc' }

    mountView()
    await flush()

    expect(mockGetAdminChildren.mock.calls.length).toBe(1)
    expect(mockGetAdminChildren).toHaveBeenCalledWith(1)
  })
})
