import { describe, it, expect, vi, beforeEach } from 'vitest'
import { mount, type VueWrapper } from '@vue/test-utils'
import { nextTick, type App } from 'vue'
import DriveView from '@/views/front/DriveView.vue'
import DriveTree from '@/components/common/DriveTree.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { DriveChildrenResponse, DriveTreeNode, DriveTreeResponse } from '@/types/drive'

/**
 * 访客侧空态判定的回归测试
 *
 * ## 背景
 *
 * UI 设计《阶段二-界面设计》§3.5 规定访客侧有**三种**不同的空态：
 *
 * | 场景 | 空态类型 | 文案 |
 * | --- | --- | --- |
 * | 根目录为空 | `root` | 「这里还没有公开文件」 |
 * | 某个目录**确实**没东西 | `dir` | 「这个目录是空的」 |
 * | 目录里**所有子节点都是私有的**（剪枝后为空） | `pruned` | 「此目录下没有可公开的内容」 |
 *
 * ## 曾经的 bug
 *
 * 原实现用「树接口 items 长度 vs 内容列表 items 长度」的差值来区分后两种：
 *
 * ```ts
 * const treeCount = treeChildCount.value
 * if (treeCount !== null && treeCount > 0) return 'pruned'
 * ```
 *
 * ⚠️ **但这两个接口走的是同一个剪枝函数**（后端 `list_visible_children`），
 *    返回长度**恒等** → 差值永远是 0 → `pruned` 是**死代码**。
 *
 *    实测：
 *    ```
 *    目录 1 → 树接口 items: 3 | 内容列表 items: 3  → 差值: 0
 *    目录 7 → 树接口 items: 0 | 内容列表 items: 0  → 差值: 0   ← 该目录确有一个 private 子目录
 *    ```
 *
 * 结果：访客看到「此目录为空」，而事实是「有内容，只是不公开」。
 *
 * ⚠️ 这不只是措辞问题 —— 「此目录为空」等于告诉访客「这目录确实是空的」，
 *    而「没有可公开的内容」只暗示有内容、不说有几个、不说什么内容。
 *
 * ## 现在的判据
 *
 * 用 `node.hasChildren`（**真实口径**：这个目录**实际**有没有子节点）。
 * 它在 `GET /drive/nodes/{id}/children` 的响应里就带回来了 —— 深链也能正确判定。
 */

/** 根节点 ID —— 契约 §2.2 固定为 1 */
const ROOT_ID = 1

/** 被访客看到的目录（真实口径有子节点，但子节点全是私有的 → 剪枝后为空） */
const VAULT_ID = 7
/** 真的没有子节点的目录 */
const FRESH_DIR_ID = 9

/* ---------------- mock ---------------- */

const mockGetPublicChildren = vi.fn()
const mockGetPublicNode = vi.fn()
const mockGetPublicTree = vi.fn()

vi.mock('@/api/drive', () => ({
  getPublicChildren: (...args: unknown[]) => mockGetPublicChildren(...args),
  getPublicNode: (...args: unknown[]) => mockGetPublicNode(...args),
  getPublicTree: (...args: unknown[]) => mockGetPublicTree(...args),
  buildDownloadUrl: (id: number) => `/api/drive/files/${id}/download`,
  buildContentUrl: (id: number) => `/api/drive/files/${id}/content`,
  resolveApiPath: (p: string) => p,
}))

/**
 * 路由 mock
 *
 * ⚠️ `DriveView` 用 `route.query.dir` 读当前目录、`router.replace` 切目录 ——
 *    没有真实 router 会直接抛 `Cannot read properties of undefined (reading 'query')`。
 */
const mockRoute = { query: {} as Record<string, string | undefined> }

vi.mock('vue-router', () => ({
  useRoute: () => mockRoute,
  useRouter: () => ({ replace: vi.fn(), back: vi.fn() }),
}))

/**
 * 内容列表响应
 *
 * ⚠️ `node.hasChildren` 是**真实口径** —— 这正是本次要锁住的行为。
 */
function childrenResp(
  id: number,
  name: string,
  hasChildren: boolean,
  items: DriveChildrenResponse<never>['items'] = [],
): DriveChildrenResponse<never> {
  return {
    node: { id, parentId: id === ROOT_ID ? null : ROOT_ID, name, kind: 'dir', hasChildren },
    items,
  }
}

/** 树子项 */
function treeItem(id: number, name: string, hasChildren: boolean): DriveTreeNode {
  return {
    id,
    parentId: ROOT_ID,
    name,
    kind: 'dir',
    hasChildren,
    createdAt: '2026-11-28T00:00:00Z',
    updatedAt: '2026-11-28T00:00:00Z',
  }
}

/** 树响应 —— `node.hasChildren` 是**真实口径** */
function treeResp(nodeHasChildren: boolean, items: DriveTreeNode[] = []): DriveTreeResponse {
  return {
    node: {
      id: ROOT_ID,
      parentId: null,
      name: '根目录',
      kind: 'dir',
      hasChildren: nodeHasChildren,
    },
    items,
  }
}

/** 挂载访客网盘页 */
function mountView(): VueWrapper {
  return mount(DriveView, {
    global: {
      plugins: [
        {
          install(app: App) {
            setupElementPlus(app)
          },
        },
      ],
      stubs: {
        RouterLink: true,
      },
    },
  })
}

/** 等请求落地并让 Vue 完成渲染 */
async function flush(): Promise<void> {
  await nextTick()
  await new Promise((r) => setTimeout(r, 50))
  await nextTick()
  await new Promise((r) => setTimeout(r, 50))
  await nextTick()
}

beforeEach(() => {
  vi.clearAllMocks()
  mockRoute.query = {}
  // 默认：节点详情可用（祖先链），树接口返回根下两个目录
  mockGetPublicNode.mockResolvedValue({
    node: {
      id: ROOT_ID,
      parentId: null,
      name: '根目录',
      kind: 'dir',
      size: 0,
      mime: null,
      createdAt: '',
      updatedAt: '',
    },
    ancestors: [],
    downloadUrl: null,
    contentUrl: null,
  })
  mockGetPublicTree.mockResolvedValue(treeResp(true, [treeItem(VAULT_ID, 'vault', false)]))
})

/* ---------------- 内容区空态 ---------------- */

describe('访客内容区空态判定', () => {
  it('真的空目录 → emptyKind 为 dir（不是 pruned）', async () => {
    // 真实口径 = false：这个目录确实没有任何子节点
    mockRoute.query = { dir: String(FRESH_DIR_ID) }
    mockGetPublicChildren.mockResolvedValue(childrenResp(FRESH_DIR_ID, 'fresh-dir', false))

    const wrapper = mountView()
    await flush()

    expect(wrapper.find('.drive-file-table__empty-title').text()).toBe('此目录为空')
  })

  it('子节点全私有（剪枝后为空）→ emptyKind 为 pruned', async () => {
    // 真实口径 = true：目录**实际**有子节点，只是全被剪掉了
    mockRoute.query = { dir: String(VAULT_ID) }
    mockGetPublicChildren.mockResolvedValue(childrenResp(VAULT_ID, 'vault', true))

    const wrapper = mountView()
    await flush()

    expect(wrapper.find('.drive-file-table__empty-title').text()).toBe('此目录下没有可公开的内容')
    // 描述也必须是「没有对外开放」，不能是「里面暂时没有可下载的文件」
    expect(wrapper.find('.drive-file-table__empty-desc').text()).toBe('里面的内容没有对外开放。')
  })

  it('根目录 → emptyKind 为 root', async () => {
    mockRoute.query = {}
    mockGetPublicChildren.mockResolvedValue(childrenResp(ROOT_ID, '根目录', false))

    const wrapper = mountView()
    await flush()

    expect(wrapper.find('.drive-file-table__empty-title').text()).toBe('这里还没有公开文件')
  })

  it('有可见子节点时不该显示任何空态', async () => {
    mockRoute.query = { dir: String(ROOT_ID) }
    mockGetPublicChildren.mockResolvedValue({
      node: { id: ROOT_ID, parentId: null, name: '根目录', kind: 'dir', hasChildren: true },
      items: [
        {
          id: 2,
          parentId: ROOT_ID,
          name: 'media',
          kind: 'dir',
          size: 0,
          mime: null,
          createdAt: '',
          updatedAt: '',
        },
      ],
    })

    const wrapper = mountView()
    await flush()

    expect(wrapper.find('.drive-file-table__empty').exists()).toBe(false)
  })

  it('深链进来时也靠 node.hasChildren 判定，不依赖树是否加载过', async () => {
    // 树接口只在根上被调用过 —— 深链目录 7 在树上不存在
    mockRoute.query = { dir: String(VAULT_ID) }
    mockGetPublicChildren.mockResolvedValue(childrenResp(VAULT_ID, 'vault', true))

    const wrapper = mountView()
    await flush()

    expect(wrapper.find('.drive-file-table__empty-title').text()).toBe('此目录下没有可公开的内容')
  })

  it('不再多发树接口请求来数子节点', async () => {
    mockRoute.query = { dir: String(VAULT_ID) }
    mockGetPublicChildren.mockResolvedValue(childrenResp(VAULT_ID, 'vault', true))

    mountView()
    await flush()

    // 树只被组件自己调用一次（渲染目录树），
    // **内容区**不该再为了判空态额外调一次
    // 断言调用次数不多于 1 —— 曾经的实现会调 2 次
    expect(mockGetPublicTree.mock.calls.length).toBeLessThanOrEqual(1)
  })
})

/* ---------------- 树节点级提示 ---------------- */

/**
 * 挂载目录树
 *
 * ⚠️ `treeApi` 负责按 parentId 返回响应 ——
 *    `node.hasChildren` 是**真实口径**，`items` 是**可见口径**。
 */
function mountTree(
  byParent: Map<number, { nodeHasChildren: boolean; items: DriveTreeNode[] }>,
  mode: 'visitor' | 'admin' = 'visitor',
): VueWrapper {
  const treeApi = (parentId: number): Promise<DriveTreeResponse> => {
    const hit = byParent.get(parentId)
    if (!hit) {
      return Promise.resolve({
        node: {
          id: parentId,
          parentId: null,
          name: 'x',
          kind: 'dir',
          hasChildren: false,
        },
        items: [],
      })
    }
    return Promise.resolve({
      node: {
        id: parentId,
        parentId: null,
        name: 'x',
        kind: 'dir',
        hasChildren: hit.nodeHasChildren,
      },
      items: hit.items,
    })
  }

  return mount(DriveTree, {
    props: { mode, treeApi },
    global: {
      plugins: [
        {
          install(app: App) {
            setupElementPlus(app)
          },
        },
      ],
    },
  })
}

/** 展开某个树节点（点它的展开箭头） */
async function expandNode(wrapper: VueWrapper, label: string): Promise<void> {
  const node = wrapper
    .findAll('.el-tree-node__content')
    .find((n) => n.text().includes(label))
  expect(node, `树里应当有节点 ${label}`).toBeTruthy()
  const icon = node!.find('.el-tree-node__expand-icon')
  await icon.trigger('click')
  await flush()
}

describe('树节点级「没有可公开的内容」提示', () => {
  it('子节点全私有的目录 → 节点上显示提示', async () => {
    const wrapper = mountTree(
      new Map([
        // 根下有 vault，可见口径 hasChildren=false（子节点全私有 → 剪枝后为空）
        [ROOT_ID, { nodeHasChildren: true, items: [treeItem(VAULT_ID, 'vault', false)] }],
        // 展开 vault：真实口径有子节点，可见口径 0 个 → 剪枝空
        [VAULT_ID, { nodeHasChildren: true, items: [] }],
      ]),
    )
    await flush()
    await expandNode(wrapper, 'vault')

    const pruned = wrapper.findAll('.drive-tree__pruned')
    expect(pruned.length).toBe(1)
    expect(pruned[0].text()).toBe('此目录下没有可公开的内容')
  })

  it('真的空目录 → 节点上**不**显示提示', async () => {
    const wrapper = mountTree(
      new Map([
        [ROOT_ID, { nodeHasChildren: true, items: [treeItem(FRESH_DIR_ID, 'fresh-dir', false)] }],
        // 展开 fresh-dir：真实口径 = false（真的没有子节点）
        [FRESH_DIR_ID, { nodeHasChildren: false, items: [] }],
      ]),
    )
    await flush()
    await expandNode(wrapper, 'fresh-dir')

    expect(wrapper.find('.drive-tree__pruned').exists()).toBe(false)
  })

  it('有可见子节点的目录 → 节点上不显示提示', async () => {
    const wrapper = mountTree(
      new Map([
        [ROOT_ID, { nodeHasChildren: true, items: [treeItem(2, 'media', true)] }],
        [2, { nodeHasChildren: true, items: [treeItem(3, 'images', false)] }],
      ]),
    )
    await flush()
    await expandNode(wrapper, 'media')

    expect(wrapper.find('.drive-tree__pruned').exists()).toBe(false)
  })

  it('文件节点永远不会显示这句提示', async () => {
    const file: DriveTreeNode = {
      id: 5,
      parentId: ROOT_ID,
      name: 'readme.txt',
      kind: 'file',
      hasChildren: false,
      createdAt: '',
      updatedAt: '',
    }
    const wrapper = mountTree(new Map([[ROOT_ID, { nodeHasChildren: true, items: [file] }]]))
    await flush()

    expect(wrapper.find('.drive-tree__pruned').exists()).toBe(false)
  })

  it('访客侧：没有可见子节点的目录仍可展开（否则访客看不到「剪枝空」的提示）', async () => {
    const wrapper = mountTree(
      new Map([
        [ROOT_ID, { nodeHasChildren: true, items: [treeItem(VAULT_ID, 'vault', false)] }],
        [VAULT_ID, { nodeHasChildren: true, items: [] }],
      ]),
    )
    await flush()

    // vault 的可见口径 hasChildren = false（剪枝后为空），
    // 但它**必须**能展开 —— 否则「此目录下没有可公开的内容」永远不出现
    const icon = wrapper
      .findAll('.el-tree-node__content')
      .find((n) => n.text().includes('vault'))!
      .find('.el-tree-node__expand-icon')
    expect(icon.classes()).not.toContain('is-leaf')
  })

  it('后台侧：没有可见子节点的目录不可展开（后台不剪枝，箭头是多余的）', async () => {
    const wrapper = mountTree(
      new Map([
        [ROOT_ID, { nodeHasChildren: true, items: [treeItem(FRESH_DIR_ID, 'fresh-dir', false)] }],
        [FRESH_DIR_ID, { nodeHasChildren: false, items: [] }],
      ]),
      'admin',
    )
    await flush()

    const icon = wrapper
      .findAll('.el-tree-node__content')
      .find((n) => n.text().includes('fresh-dir'))!
      .find('.el-tree-node__expand-icon')
    expect(icon.classes()).toContain('is-leaf')
  })
})
