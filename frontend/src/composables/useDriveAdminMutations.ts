import { ElMessage } from 'element-plus'
import { ApiCode, ApiError } from '@/types/common'
import {
  batchSetPermission,
  createDriveFolder,
  deleteDriveNode,
  getAdminTree,
  moveDriveNode,
  renameDriveNode,
  setDrivePermission,
} from '@/api/driveAdmin'
import { getDriveReferences, ensureMediaDirs } from '@/api/phaseFour'
import { useDriveAdminStore } from '@/stores/driveAdmin'
import { computeDeleteStats, formatBytes, type DeleteStats } from '@/utils/driveTree'
import type { DriveNodeAdmin } from '@/types/drive'
import type { MediaReference } from '@/types/phaseFour'
import type { Permission } from '@/types/enums'

/**
 * 后台网盘的写操作
 *
 * ⚠️ 变更后必须同时刷新列表与树 —— 改权限会影响所有子孙的生效值。
 * ⚠️ 删除前先查媒体引用（R-05），被引用时默认拒绝，需显式 force。
 * ⚠️ 权限校验在服务端，前端禁用按钮只是体验，不是安全边界。
 */

export function useDriveAdminMutations() {
  const adminStore = useDriveAdminStore()
  let listItems: DriveNodeAdmin[] = []

  function bindList(items: DriveNodeAdmin[]): void {
    listItems = items
  }

  let refresh: () => Promise<void> = async () => {}

  function bindRefresh(fn: () => Promise<void>): void {
    refresh = fn
  }

  async function ensureSubtreeLoaded(id: number): Promise<void> {
    const node = adminStore.nodeOf(id) ?? listItems.find((i) => i.id === id)
    if (node && node.kind === 'file') return
    if (!node) {
      await loadSubtree(id)
      return
    }
    const hasChildren = 'hasChildren' in node ? node.hasChildren : undefined
    if (hasChildren === false) return
    if (adminStore.isFullyLoaded(id)) return
    await loadSubtree(id)
  }

  async function loadSubtree(id: number): Promise<void> {
    const res = await getAdminTree(id)
    adminStore.putNodes(res.items)
    adminStore.markLoaded(id, res.items.map((i) => i.id))
    for (const child of res.items) {
      if (child.hasChildren) await ensureSubtreeLoaded(child.id)
    }
  }

  function computeStats(nodeId: number): DeleteStats {
    return computeDeleteStats(
      nodeId,
      (id) => adminStore.nodeOf(id) ?? listItems.find((i) => i.id === id),
      (id) => adminStore.childIdsOf(id),
      (id) => adminStore.isFullyLoaded(id),
    )
  }

  /** 查询媒体引用统计 —— 失败时按空列表处理，不阻断删除流程 */
  async function referencesFor(nodeId: number): Promise<MediaReference[]> {
    try {
      const res = await getDriveReferences(nodeId)
      return res.references
    } catch {
      return []
    }
  }

  /** 一键建媒体目录（N-11）—— 后端保证幂等 */
  async function createMediaDirs(): Promise<void> {
    const res = await ensureMediaDirs()
    ElMessage.success(
      res.created.length > 0 ? `已创建 ${res.created.length} 个媒体目录` : '媒体目录均已存在',
    )
    await refresh()
  }

  async function createFolder(parentId: number, name: string): Promise<void> {
    await createDriveFolder({ parentId, name })
    ElMessage.success('文件夹已创建')
    await refresh()
  }

  async function rename(id: number, name: string): Promise<void> {
    await renameDriveNode(id, { name })
    ElMessage.success('已重命名')
    await refresh()
  }

  async function savePermission(id: number, permission: Permission): Promise<void> {
    await setDrivePermission(id, { permission })
    ElMessage.success('权限已更新')
    await refresh()
  }

  async function saveBatchPermission(nodeIds: number[], permission: Permission): Promise<void> {
    try {
      const res = await batchSetPermission({ nodeIds, permission })
      ElMessage.success(`已更新 ${res.updated} 个节点的权限`)
      await refresh()
    } catch (err) {
      if (err instanceof ApiError && err.code === ApiCode.NODE_NOT_FOUND) {
        ElMessage.error('节点列表中存在无效项，操作未执行')
      } else {
        ElMessage.error(err instanceof Error ? err.message : '批量设置失败，请稍后再试')
      }
      throw err
    }
  }

  async function move(id: number, parentId: number): Promise<void> {
    await moveDriveNode(id, { parentId })
    ElMessage.success('已移动')
    await refresh()
  }

  /** 删除节点（递归）；force = true 表示管理员已知晓裂图风险 */
  async function remove(
    id: number,
    previewFileCount: number | null,
    onRemoved: () => void,
    force = false,
  ): Promise<void> {
    const res = await deleteDriveNode(id, force)
    adminStore.removeSubtree(id)
    onRemoved()
    ElMessage.success(`已删除 ${res.deletedFiles} 个文件，释放 ${formatBytes(res.freedBytes)}`)
    if (previewFileCount !== null && previewFileCount !== res.deletedFiles) {
      ElMessage.warning('实际删除数量与预览不一致')
    }
    await refresh()
  }

  async function statsFor(node: DriveNodeAdmin): Promise<DeleteStats> {
    if (node.kind !== 'dir') {
      return { fileCount: 1, dirCount: 0, totalBytes: node.size, complete: true }
    }
    try {
      await ensureSubtreeLoaded(node.id)
      return computeStats(node.id)
    } catch {
      return { fileCount: 0, dirCount: 1, totalBytes: 0, complete: false }
    }
  }

  function describeNameError(err: unknown): string {
    if (!(err instanceof ApiError)) return '操作失败，请稍后再试'
    if (err.code === ApiCode.NAME_CONFLICT) return '同级目录下已存在同名文件或目录'
    if (err.code === ApiCode.INVALID_FILE_NAME) {
      return '名称不合法，不能包含路径分隔符或 < > : " | ? * 等字符'
    }
    return err.message
  }

  function notifyUpload(node: DriveNodeAdmin): void {
    ElMessage.success(`${node.name} 上传成功`)
    const parentPath = node.path.replace(/\/[^/]+$/, '')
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
    referencesFor,
    createMediaDirs,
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
