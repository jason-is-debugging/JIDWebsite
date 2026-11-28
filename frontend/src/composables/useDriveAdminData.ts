import { ref } from 'vue'
import { getAdminChildren, getAdminNode, getAdminTree } from '@/api/driveAdmin'
import { useDriveAdminStore } from '@/stores/driveAdmin'
import { DRIVE_ROOT_ID } from '@/utils/driveConstants'
import type { DriveAncestor, DriveNodeAdmin, DriveNodeDetail } from '@/types/drive'

/**
 * 后台网盘页面的**数据加载**
 *
 * ## 为什么抽出来
 *
 * `DriveAdminView.vue` 的脚本里摊着四段加载逻辑：
 * 内容列表、当前目录详情（面包屑 + 路径）、选中节点详情、变更后刷新。
 * 它们与「对话框」和「三栏布局」是两件不相干的事 ——
 * 全摊在页面里，页面文件就超过了项目约定的 300 行上限。
 *
 * ⚠️ **纯搬移，不改行为** —— 每一段逻辑与原来逐字等价。
 *
 * ## 三条独立的加载线
 *
 * | 函数 | 拉什么 | 谁在用 |
 * | --- | --- | --- |
 * | `loadChildren` | 当前目录的内容列表 | 中间栏 |
 * | `loadCurrentDir` | **当前目录**自己的详情（路径 + 祖先链） | 面包屑 + 对话框的落点提示 |
 * | `loadDetail` | **选中节点**的详情 | 权限面板 |
 *
 * ⚠️ **`loadCurrentDir` 与 `loadDetail` 是两回事**（UI 设计 §3.2）：
 *    面包屑描述的是「当前列表在哪一层」，权限面板描述的是「选中了谁」，
 *    两者可以是不同的节点。混起来会把面包屑串到别的分支上。
 *
 * ⚠️ **请求序号** —— 快速切目录时先发的请求可能后到，
 *    旧响应把路径写回去，面包屑会显示上一层。两处各有一个序号。
 */
export function useDriveAdminData() {
  const adminStore = useDriveAdminStore()

  /** 当前列表所在目录 */
  const currentDirId = ref(DRIVE_ROOT_ID)

  /** 权限面板的目标节点（选中态） */
  const selectedNodeId = ref<number | null>(null)

  /** 选中的节点详情 —— 权限面板的数据源 */
  const detail = ref<DriveNodeDetail | null>(null)

  /** 内容列表 */
  const items = ref<DriveNodeAdmin[]>([])

  /** 祖先链 —— 面包屑用 */
  const ancestors = ref<DriveAncestor[]>([])

  /** 当前目录名 */
  const currentName = ref('根目录')

  /**
   * 当前目录的路径 —— 独立于「选中节点」的路径
   *
   * ⚠️ **为什么必须分开**：`selectedNodeId`（权限面板的目标）
   *    与 `currentDirId`（列表所在目录）是两个独立状态（UI 设计 §3.2）。
   *    管理员在根目录的列表里点了 `media`（只是选中，没进目录），
   *    此时「新建文件夹」的落点仍然是**当前目录**（根）。
   *
   *    曾经这里读的是 `detail.path`（选中节点的路径），
   *    导致对话框显示「创建到：/media」但实际提交 `parent_id = 根` ——
   *    **显示与落点不一致**，管理员会在错误的目录下建目录。
   *
   *    面包屑也用这份数据 —— 面包屑描述的是**当前列表在哪一层**，
   *    不是「权限面板选中了谁」。
   */
  const currentDirPath = ref('')

  /** 列表加载中 */
  const loading = ref(false)

  /** 列表错误 */
  const listError = ref('')

  /** 详情加载中 */
  const detailLoading = ref(false)

  /** 请求序号 —— 丢弃过期响应，避免快速切换目录时显示错乱 */
  let requestSeq = 0

  /** 当前目录详情的请求序号 —— 与上面同样的竞态 */
  let currentDirSeq = 0

  /**
   * 加载当前目录的内容列表
   */
  async function loadChildren(dirId: number): Promise<void> {
    const seq = ++requestSeq
    loading.value = true
    listError.value = ''
    try {
      const res = await getAdminChildren(dirId)
      if (seq !== requestSeq) return
      items.value = res.items
      currentName.value = res.node.name
    } catch (err) {
      if (seq !== requestSeq) return
      items.value = []
      listError.value = err instanceof Error ? err.message : '文件列表加载失败'
    } finally {
      if (seq === requestSeq) loading.value = false
    }
  }

  /**
   * 加载**当前目录**自己的详情 —— 面包屑祖先链 + 完整路径
   *
   * ⚠️ **与「选中节点」的详情是两回事**：
   *    `loadDetail` 拉的是**选中节点**（权限面板的目标），
   *    面包屑与「创建到 / 上传到」路径描述的是**当前列表所在目录**。
   *    两者可以是不同的节点（UI 设计 §3.2 明确它们是独立状态）。
   *
   * ⚠️ 内容列表接口的 `node` 不带 path（契约 §3.3），
   *    只能从目录自己的详情拿。
   *
   * ⚠️ **请求序号** —— 与 `loadChildren` 同样的竞态：
   *    快速切目录时，先发的请求可能后到 → 旧响应把路径写回去，
   *    面包屑与「创建到」路径就会显示上一层。
   */
  async function loadCurrentDir(dirId: number): Promise<void> {
    const seq = ++currentDirSeq
    try {
      const res = await getAdminNode(dirId)
      if (seq !== currentDirSeq) return
      currentDirPath.value = res.path
      ancestors.value = res.ancestors
      currentName.value = res.name
    } catch {
      if (seq !== currentDirSeq) return
      // 拿不到就退化：面包屑只显示当前目录名
      currentDirPath.value = ''
      ancestors.value = []
    }
  }

  /**
   * 加载节点详情 —— 权限面板的数据源
   *
   * ⚠️ **不写 ancestors** —— 面包屑的祖先链描述的是「当前列表在哪一层」，
   *    由 [`loadCurrentDir`] 负责。选中节点与当前目录可以是不同的节点，
   *    这里写会把面包屑串到别的分支上。
   */
  async function loadDetail(nodeId: number): Promise<void> {
    detailLoading.value = true
    try {
      const res = await getAdminNode(nodeId)
      detail.value = res
    } catch {
      detail.value = null
    } finally {
      detailLoading.value = false
    }
  }

  /**
   * 变更后刷新 —— 列表 + 树 + 权限面板
   *
   * ⚠️ 改权限后子孙的生效值也变了，所以**列表整页重新拉取**
   *    （阶段二不分页，成本可接受）。
   */
  async function refreshAfterMutation(): Promise<void> {
    await loadChildren(currentDirId.value)
    // 刷新当前目录的树子节点 —— has_children 可能变了
    const res = await getAdminTree(currentDirId.value)
    adminStore.putNodes(res.items)
    adminStore.markLoaded(currentDirId.value, res.items.map((i) => i.id))
    // 刷新当前目录的路径与面包屑 —— 重命名/移动后路径会变
    await loadCurrentDir(currentDirId.value)
    // 权限面板重新拉 —— 目标节点自身的生效值也变了
    if (selectedNodeId.value !== null) {
      await loadDetail(selectedNodeId.value)
    }
  }

  /** 选中节点 —— 权限面板的目标 */
  async function selectNode(nodeId: number): Promise<void> {
    selectedNodeId.value = nodeId
    await loadDetail(nodeId)
  }

  return {
    currentDirId,
    selectedNodeId,
    detail,
    items,
    ancestors,
    currentName,
    currentDirPath,
    loading,
    listError,
    detailLoading,
    loadChildren,
    loadCurrentDir,
    loadDetail,
    refreshAfterMutation,
    selectNode,
  }
}
