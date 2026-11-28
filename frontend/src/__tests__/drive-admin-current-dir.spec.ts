import { describe, expect, it, vi, beforeEach, afterEach } from 'vitest'
import { mount } from '@vue/test-utils'
import { nextTick, type App } from 'vue'
import { createPinia } from 'pinia'
import DriveAdminView from '@/views/admin/DriveAdminView.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { DriveNodeAdmin } from '@/types/drive'

/**
 * 后台管理页 —— 「当前目录」与「选中节点」是两个独立状态
 *
 * ## 曾经的 bug
 *
 * `currentDirPath` 直接读 `detail.path`，而 `detail` 是**选中节点**的详情
 * （UI 设计 §3.2：选中节点 = 权限面板的目标，当前目录 = 列表所在目录）。
 *
 * 表现：管理员在**根目录**的列表里点了 `media`（只是选中，没进目录），
 * 再点「新建文件夹」→ 对话框显示「创建到：/media」，
 * 但实际提交的 `parent_id` 是 `currentDirId`（**根**）。
 *
 * ⚠️ **显示的路径与实际落点不一致** —— 管理员以为建在 /media 下，
 *    实际建在根下。目录一多就彻底找不着了。
 *
 * 面包屑同样受影响：`ancestors` 原本也由 `loadDetail`（选中节点）写入，
 * 面包屑描述的是「当前列表在哪一层」，却被串到了选中节点的分支上。
 */

const mockGetAdminChildren = vi.fn()
const mockGetAdminNode = vi.fn()
const mockGetAdminTree = vi.fn()

vi.mock('@/api/driveAdmin', () => ({
  getAdminChildren: (...a: unknown[]) => mockGetAdminChildren(...a),
  getAdminNode: (...a: unknown[]) => mockGetAdminNode(...a),
  getAdminTree: (...a: unknown[]) => mockGetAdminTree(...a),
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

async function flush(): Promise<void> {
  await nextTick()
  await new Promise((r) => setTimeout(r, 60))
  await nextTick()
  await new Promise((r) => setTimeout(r, 60))
  await nextTick()
}

/** 根目录下的 media 目录条目 */
const mediaItem: DriveNodeAdmin = {
  id: 10,
  parentId: 1,
  name: 'media',
  kind: 'dir',
  size: 0,
  mime: null,
  createdAt: '',
  updatedAt: '',
  path: 'media',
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
}

/** 根目录自己的详情（path 为空） */
function rootDetail() {
  return {
    id: 1,
    parentId: null,
    name: '根目录',
    kind: 'dir',
    path: '',
    size: 0,
    mime: null,
    permission: 'public',
    effectivePermission: 'public',
    permissionSource: 'self',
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
  }
}

function mountView() {
  return mount(DriveAdminView, {
    global: { plugins: [createPinia(), { install(app: App) { setupElementPlus(app) } }] },
    attachTo: document.body,
  })
}

beforeEach(() => {
  vi.clearAllMocks()
  mockRoute.query = {}
  mockGetAdminChildren.mockResolvedValue({
    node: { id: 1, parentId: null, name: '根目录', kind: 'dir', hasChildren: true },
    items: [mediaItem],
  })
  mockGetAdminNode.mockResolvedValue(rootDetail())
  mockGetAdminTree.mockResolvedValue({
    node: { id: 1, parentId: null, name: '根目录', kind: 'dir', hasChildren: false },
    items: [],
  })
})

afterEach(() => {
  // ⚠️ el-dialog 是 append-to-body —— 卸载后 DOM 还留在 body 里，
  //    会让下一个用例的 querySelector 拿到旧的对话框。
  document.body.innerHTML = ''
})

describe('后台管理页 —— 当前目录路径与选中节点解耦', () => {
  it('选中子节点后，「新建文件夹」显示的仍是当前目录的路径', async () => {
    // ⚠️ 选中 media 后，**选中节点**的详情是 media（path = 'media'），
    //    旧实现读的就是它 —— 对话框会显示「创建到：/media」，
    //    而实际落点是当前目录（根）。这里必须让 mock 如实反映这一点。
    mockGetAdminNode.mockImplementation(async (id: number) => {
      if (id === 1) return rootDetail()
      return {
        ...rootDetail(),
        id: 10,
        parentId: 1,
        name: 'media',
        path: 'media',
        permission: 'inherit',
        permissionSource: 'inherited',
        permissionSourceNodeId: 1,
        ancestors: [{ id: 1, name: '根目录', path: '' }],
      }
    })

    const w = mountView()
    await flush()

    // 单击列表行 → 只是**选中** media（不进目录）
    await w.findAll('.drive-admin-table__row')[0].trigger('click')
    await flush()

    // 打开新建对话框
    const btn = w.findAll('button').find((b) => b.text().includes('新建文件夹'))
    await btn!.trigger('click')
    await flush()

    const targets = Array.from(document.body.querySelectorAll('.drive-name__target'))
    expect(targets.length).toBeGreaterThan(0)
    const target = targets[targets.length - 1]!
    // ⚠️ 当前目录是根 → 路径应为空（不是 /media）
    expect(target.textContent).not.toContain('/media')
  })

  it('面包屑跟随当前目录，而不是选中节点', async () => {
    mockGetAdminNode.mockImplementation(async (id: number) => {
      if (id === 1) return rootDetail()
      return {
        ...rootDetail(),
        id: 10,
        parentId: 1,
        name: 'media',
        path: 'media',
        permission: 'inherit',
        permissionSource: 'inherited',
        permissionSourceNodeId: 1,
        ancestors: [{ id: 1, name: '根目录', path: '' }],
      }
    })

    const w = mountView()
    await flush()

    // 选中 media → 祖先链应描述**当前目录**（根），不是 media 的祖先
    await w.findAll('.drive-admin-table__row')[0].trigger('click')
    await flush()

    const links = w.findAll('.drive-breadcrumb__link')
    // 根目录没有祖先 → 面包屑没有可点的祖先链接
    expect(links.length).toBe(0)
  })

  it('进入子目录后，「新建文件夹」显示子目录的路径', async () => {
    mockGetAdminNode.mockImplementation(async (id: number) => {
      if (id === 1) return rootDetail()
      return {
        ...rootDetail(),
        id: 10,
        parentId: 1,
        name: 'media',
        path: 'media',
        permission: 'inherit',
        permissionSource: 'inherited',
        permissionSourceNodeId: 1,
        ancestors: [{ id: 1, name: '根目录', path: '' }],
      }
    })

    const w = mountView()
    await flush()

    // 双击进入 media（进入后列表会变空，但对话框的路径应变成 /media）
    await w.findAll('.drive-admin-table__row')[0].trigger('dblclick')
    await flush()
    await new Promise((r) => setTimeout(r, 60))
    await flush()

    const btn = w.findAll('button').find((b) => b.text().includes('新建文件夹'))
    await btn!.trigger('click')
    await flush()

    // ⚠️ el-dialog 是 append-to-body —— 上一个用例的对话框还留在 document.body 里，
    //    `querySelector` 会拿到**第一个**（旧的）。要取最后一个。
    const targets = Array.from(document.body.querySelectorAll('.drive-name__target'))
    expect(targets.length).toBeGreaterThan(0)
    const target = targets[targets.length - 1]!
    expect(target.textContent).toContain('/media')
  })
})
