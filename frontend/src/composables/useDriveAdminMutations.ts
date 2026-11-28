import { ElMessage } from 'element-plus'
import {
  batchSetPermission,
  createDriveFolder,
  deleteDriveNode,
  getAdminTree,
  moveDriveNode,
  renameDriveNode,
  setDrivePermission,
} from '@/api/driveAdmin'
import { useDriveAdminStore } from '@/stores/driveAdmin'
import { computeDeleteStats, formatBytes, type DeleteStats } from '@/utils/driveTree'
import { ApiCode, ApiError } from '@/types/common'
import type { DriveNodeAdmin } from '@/types/drive'
import type { Permission } from '@/types/enums'

/**
 * 后台网盘的写操作
 *
 * ⚠️ **为什么单独抽出来**：写操作（新建 / 重命名 / 删除 / 改权限 / 移动 / 批量）
 *    有三件共用的东西：
 *    1. 变更后**必须同时刷新列表与树**（契约 §1.9 边界 3）——
 *       改一个目录的权限会改变它所有子孙的生效值
 *    2. 错误提示的措辞各不相同但都属于"管理员操作失败"
 *    3. 删除前要**递归加载完整子树**才能算准统计（契约 B-34 决策 D）
 *
 *    这些逻辑塞进页面文件会让页面超过 300 行，抽出来后两边都清爽。
 *
 * ⚠️ **权限校验在服务端** —— 前端禁不禁用按钮只是体验，不是安全边界。
 */

export function useDriveAdminMutations() {
  const adminStore = useDriveAdminStore()

  /** 删除统计 —— 由页面层提供内容列表的兜底取数 */
  let listItems: DriveNodeAdmin[] = []

  /** 挂载列表取数函数 —— 内容列表里的条目带 size，树节点没有 */
  function bindList(items: DriveNodeAdmin[]): void {
    listItems = items
  }

  /** 刷新回调 —— 由页面层实现（重新拉列表 / 树 / 详情） */
  let refresh: () => Promise<void> = async () => {}

  function bindRefresh(fn: () => Promise<void>): void {
    refresh = fn
  }

  /**
   * 递归加载子树 —— 保证删除统计覆盖完整范围
   *
   * ⚠️ 树是懒加载的，没展开过的子树前端没有数据，
   *    直接统计会偏小 —— 管理员看到的数字必须是删除范围的真值。
   */
  async function ensureSubtreeLoaded(id: number): Promise<void> {
    const node = adminStore.nodeOf(id) ?? listItems.find((i) => i.id === id)

    // 文件永远是叶子
    if (node && node.kind === 'file') return

    // ⚠️ **节点完全不在前端手上时也要继续加载**。
    //
    // 管理员可能从没展开过目录树 —— store 里只有树展开过的节点，
    // 内容列表（listItems）里的节点不在 store 里。
    // 原来这里 `if (!node) return` 直接放弃 →
    // 子树从未加载 → 统计必然不完整，且**文件数是 0**。
    if (!node) {
      await loadSubtree(id)
      return
    }

    // ⚠️ `hasChildren` 只有树节点（DriveTreeNode）有。
    //    内容列表条目（DriveNodeAdmin）没有这个字段 → undefined。
    //    **undefined 不等于「没有子节点」** —— 那只是「不知道」，
    //    直接当叶子会漏掉整棵子树。
    //    所以只有明确为 false 才算叶子。
    const hasChildren = 'hasChildren' in node ? node.hasChildren : undefined
    if (hasChildren === false) return

    // 已经完整加载过
    if (adminStore.isFullyLoaded(id)) return

    await loadSubtree(id)
  }

  /**
   * 加载某节点的直接子节点，并递归展开其中还有子节点的目录
   *
   * 抽出来是因为「已知节点」和「未知节点」两条路径都要做同一件事。
   */
  async function loadSubtree(id: number): Promise<void> {
    const res = await getAdminTree(id)
    adminStore.putNodes(res.items)
    adminStore.markLoaded(id, res.items.map((i) => i.id))

    for (const child of res.items) {
      if (child.hasChildren) await ensureSubtreeLoaded(child.id)
    }
  }

  /** 从已加载的树算统计 */
  function computeStats(nodeId: number): DeleteStats {
    return computeDeleteStats(
      nodeId,
      (id) => adminStore.nodeOf(id) ?? listItems.find((i) => i.id === id),
      (id) => adminStore.childIdsOf(id),
      (id) => adminStore.isFullyLoaded(id),
    )
  }

  /** 新建文件夹 */
  async function createFolder(parentId: number, name: string): Promise<void> {
    await createDriveFolder({ parentId, name })
    ElMessage.success('文件夹已创建')
    await refresh()
  }

  /** 重命名 */
  async function rename(id: number, name: string): Promise<void> {
    await renameDriveNode(id, { name })
    ElMessage.success('已重命名')
    await refresh()
  }

  /** 设置单节点权限 */
  async function savePermission(id: number, permission: Permission): Promise<void> {
    await setDrivePermission(id, { permission })
    ElMessage.success('权限已更新')
    // ⚠️ 必须同时刷新列表与树 —— 改一个目录的权限会改变它所有子孙的生效值
    await refresh()
  }

  /** 批量设置权限 —— 原子，任一节点不存在则整体失败 */
  async function saveBatchPermission(nodeIds: number[], permission: Permission): Promise<void> {
    try {
      const res = await batchSetPermission({ nodeIds, permission })
      ElMessage.success(`已更新 ${res.updated} 个节点的权限`)
      await refresh()
    } catch (err) {
      if (err instanceof ApiError && err.code === ApiCode.NODE_NOT_FOUND) {
        // 原子性：整个请求失败，没改任何节点
        ElMessage.error('节点列表中存在无效项，操作未执行')
      } else {
        ElMessage.error(err instanceof Error ? err.message : '批量设置失败，请稍后再试')
      }
      throw err
    }
  }

  /** 移动节点 */
  async function move(id: number, parentId: number): Promise<void> {
    await moveDriveNode(id, { parentId })
    ElMessage.success('已移动')
    await refresh()
  }

  /**
   * 删除节点（递归）
   *
   * @param previewFileCount 删除前预览的文件数 —— 与响应不一致时提示
   */
  async function remove(
    id: number,
    previewFileCount: number | null,
    onRemoved: () => void,
  ): Promise<void> {
    const res = await deleteDriveNode(id)
    adminStore.removeSubtree(id)
    onRemoved()

    ElMessage.success(`已删除 ${res.deletedFiles} 个文件，释放 ${formatBytes(res.freedBytes)}`)

    // ⚠️ 预览数字与实际不一致 → 以响应为准并额外提示（UI §3.7 缓解措施 3）
    if (previewFileCount !== null && previewFileCount !== res.deletedFiles) {
      ElMessage.warning('实际删除数量与预览不一致')
    }
    await refresh()
  }

  /** 删除前的统计 —— 目录要递归加载子树，文件直接算 */
  async function statsFor(node: DriveNodeAdmin): Promise<DeleteStats> {
    if (node.kind !== 'dir') {
      return { fileCount: 1, dirCount: 0, totalBytes: node.size, complete: true }
    }
    try {
      await ensureSubtreeLoaded(node.id)
      return computeStats(node.id)
    } catch {
      // 加载失败：统计不完整，但**不阻止删除** —— 这是管理员自己的数据
      return { fileCount: 0, dirCount: 1, totalBytes: 0, complete: false }
    }
  }

  /** 字段级错误文案 —— 重名 / 名称非法 */
  function describeNameError(err: unknown): string {
    if (!(err instanceof ApiError)) return '操作失败，请稍后再试'
    if (err.code === ApiCode.NAME_CONFLICT) return '同级目录下已存在同名文件或目录'
    if (err.code === ApiCode.INVALID_FILE_NAME) {
      return '名称不合法，不能包含路径分隔符或 < > : " | ? * 等字符'
    }
    return err.message
  }

  /** 上传成功后的提示 —— 契约 B-29：新文件权限恒为 inherit */
  function notifyUpload(node: DriveNodeAdmin): void {
    ElMessage.success(`${node.name} 上传成功`)
    const parentPath = node.path.replace(/\/[^/]+$/, '')
    // ⚠️ **「访客可见」不能写死** —— 新节点虽然自身标记恒为 inherit，
    //    但**实际生效值由祖先链决定**（契约 §3.1）：
    //    传到私有目录下的文件，访客是看不到的。
    //    曾经这里无条件写「访客可见」→ 管理员传完以为公开了，
    //    访客那边却是 404 —— 契约 §3.1 的警告正是不让前端自己推断。
    const visible = node.effectivePermission === 'public'
    ElMessage({
      message: visible
        ? `新文件权限为「继承」，当前继承自 /${parentPath}，访客可见。`
        : `新文件权限为「继承」，当前继承自 /${parentPath}，访客不可见。`,
      type: 'info',
      duration: 3000,
    })
  }

  return {
    bindList,
    bindRefresh,
    ensureSubtreeLoaded,
    computeStats,
    statsFor,
    createFolder,
    rename,
    savePermission,
    saveBatchPermission,
    move,
    remove,
    describeNameError,
    notifyUpload,
  }
}
