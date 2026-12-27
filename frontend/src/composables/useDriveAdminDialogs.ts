import { computed, ref } from 'vue'
import { ElMessage } from 'element-plus'
import { DRIVE_ROOT_ID } from '@/utils/driveConstants'
import type { DeleteStats } from '@/utils/driveTree'
import type { DriveNodeAdmin } from '@/types/drive'
import type { Permission } from '@/types/enums'
import type { MediaReference } from '@/types/phaseFour'
import type { useDriveAdminMutations } from '@/composables/useDriveAdminMutations'

/**
 * 后台网盘的**五个对话框** —— 开关状态与提交逻辑
 *
 * ## 为什么抽出来
 *
 * `DriveAdminView.vue` 的模板已经占了将近一半，剩下的脚本里塞着
 * 五个对话框的 `visible` / `target` / `submitting` / `openXxx` / `handleXxxSubmit`
 * —— 约 200 行，与「页面的数据加载」是两件毫不相干的事。
 * 页面文件超了 300 行的项目约定上限。
 *
 * ⚠️ **纯搬移，不改行为** —— 抽出来的每一段逻辑与原来逐字等价，
 *    搬完所有既有测试必须仍然全绿。
 */

/** 对话框需要的外部依赖 —— 由页面层注入 */
export interface DriveAdminDialogsDeps {
  /** 写操作 composable —— 新建 / 重命名 / 删除 / 移动 / 批量设权限 */
  mutations: ReturnType<typeof useDriveAdminMutations>
  /** 当前列表所在目录 ID —— 新建文件夹的落点 */
  currentDirId: () => number
  /** 当前目录的完整路径 —— 对话框里显示「创建到：/xxx」 */
  currentDirPath: () => string
  /** 当前列表的内容条目 —— 批量权限对话框要展示的节点 */
  items: () => DriveNodeAdmin[]
  /** 已选中的节点 ID 列表 */
  selectedIds: () => number[]
  /** 权限面板的当前目标节点详情 */
  detail: () => DriveNodeAdmin | null
  /**
   * 删除成功后的收尾 —— 页面层要把「当前目录」与「选中节点」复位
   *
   * ⚠️ 抽成回调而不是让 composable 直接改页面状态 ——
   *    页面状态（`currentDirId` / `selectedNodeId`）是页面的事，
   *    对话框 composable 不该伸手去改。
   */
  onDeleted: (node: DriveNodeAdmin) => void
  /** 选中态复位 —— 权限面板的目标被删了 */
  onSelectionCleared: () => void
}

export function useDriveAdminDialogs(deps: DriveAdminDialogsDeps) {
  const { mutations } = deps

  /* ---------------- 新建 / 重命名 ---------------- */

  const nameVisible = ref(false)
  const nameMode = ref<'create' | 'rename'>('create')
  const nameTarget = ref<DriveNodeAdmin | null>(null)
  const nameSubmitting = ref(false)
  const nameFieldError = ref('')

  /* ---------------- 上传 ---------------- */

  const uploadVisible = ref(false)

  /* ---------------- 删除 ---------------- */

  const deleteVisible = ref(false)
  const deleteTarget = ref<DriveNodeAdmin | null>(null)
  const deleteStats = ref<DeleteStats | null>(null)
  const deleteCounting = ref(false)
  const deleteSubmitting = ref(false)
  const deleteReferences = ref<MediaReference[] | null>(null)
  const deleteReferencesLoading = ref(false)

  /* ---------------- 批量权限 ---------------- */

  const batchVisible = ref(false)

  /* ---------------- 移动 ---------------- */

  const moveVisible = ref(false)
  const moveTarget = ref<DriveNodeAdmin | null>(null)
  const moveSubmitting = ref(false)

  /* ---------------- 权限保存 ---------------- */

  const permissionSaving = ref(false)

  /* ---------------- 打开动作 ---------------- */

  /** 打开新建文件夹对话框 */
  function openCreateDialog(): void {
    nameMode.value = 'create'
    nameTarget.value = null
    nameFieldError.value = ''
    nameVisible.value = true
  }

  /** 打开重命名对话框 */
  function openRenameDialog(node: DriveNodeAdmin): void {
    nameMode.value = 'rename'
    nameTarget.value = node
    nameFieldError.value = ''
    nameVisible.value = true
  }

  /** 打开批量权限对话框 */
  function openBatchDialog(): void {
    if (deps.selectedIds().length === 0) return
    batchVisible.value = true
  }

  /** 打开通用移动对话框 */
  function openMoveDialog(node: DriveNodeAdmin): void {
    moveTarget.value = node
    moveVisible.value = true
  }

  /**
   * 打开删除对话框
   *
   * ⚠️ **先确保子树已完整加载** —— 否则统计会偏小。
   *    加载期间显示「正在统计…」并禁用确认按钮。
   *    引用统计失败不阻塞删除确认，避免接口波动导致删除入口不可用。
   */
  async function openDeleteDialog(node: DriveNodeAdmin): Promise<void> {
    deleteTarget.value = node
    deleteStats.value = null
    deleteReferences.value = null
    deleteVisible.value = true
    deleteCounting.value = true
    deleteReferencesLoading.value = true
    try {
      deleteStats.value = await mutations.statsFor(node)
    } finally {
      deleteCounting.value = false
    }
    try {
      deleteReferences.value = await mutations.referencesFor?.(node.id) ?? null
    } catch {
      deleteReferences.value = null
    } finally {
      deleteReferencesLoading.value = false
    }
  }

  /* ---------------- 提交动作 ---------------- */

  /** 提交名称 —— 新建或重命名 */
  async function handleNameSubmit(name: string): Promise<void> {
    nameSubmitting.value = true
    nameFieldError.value = ''
    try {
      if (nameMode.value === 'create') {
        await mutations.createFolder(deps.currentDirId(), name)
      } else if (nameTarget.value) {
        await mutations.rename(nameTarget.value.id, name)
      }
      nameVisible.value = false
    } catch (err) {
      // 50002 重名 / 50007 名称非法 → 字段级错误，不关对话框，保留用户输入
      nameFieldError.value = mutations.describeNameError(err)
    } finally {
      nameSubmitting.value = false
    }
  }

  /** 删除确认 */
  async function handleDeleteConfirm(force = false): Promise<void> {
    const node = deleteTarget.value
    if (!node) return
    deleteSubmitting.value = true
    try {
      await mutations.remove(node.id, deleteStats.value?.fileCount ?? null, () => {
        deps.onDeleted(node)
        deps.onSelectionCleared()
        deleteVisible.value = false
      }, force)
    } catch (err) {
      ElMessage.error(err instanceof Error ? err.message : '删除失败，请稍后再试')
    } finally {
      deleteSubmitting.value = false
    }
  }

  /** 保存权限 */
  async function handleSavePermission(permission: Permission): Promise<void> {
    const target = deps.detail()
    if (!target) return
    permissionSaving.value = true
    try {
      await mutations.savePermission(target.id, permission)
    } catch (err) {
      ElMessage.error(err instanceof Error ? err.message : '保存失败，请稍后再试')
    } finally {
      // ⚠️ 无论成败都要复位 —— 否则「保存权限」按钮永久 loading 且 disabled，
      //    管理员第一次保存后**再也无法保存任何权限**。
      permissionSaving.value = false
    }
  }

  /** 提交移动 —— 通用移动，管理员自己挑的目标目录 */
  async function handleMoveSubmit(parentId: number): Promise<void> {
    const node = moveTarget.value
    if (!node) return
    moveSubmitting.value = true
    try {
      await mutations.move(node.id, parentId)
      moveVisible.value = false
    } catch (err) {
      ElMessage.error(err instanceof Error ? err.message : '移动失败，请稍后再试')
    } finally {
      moveSubmitting.value = false
    }
  }

  /**
   * 「移到公开目录」—— 一步到位，**不开对话框**
   *
   * ⚠️ 根目录恒为公开（契约 §2.2），所以 `parent_id = 1` 就是「移到公开目录」。
   *    与「移动」分开 —— 移动要管理员自己挑目标，移动对话框里才有意义。
   */
  async function handleMoveToPublic(node: DriveNodeAdmin): Promise<void> {
    moveSubmitting.value = true
    try {
      await mutations.move(node.id, DRIVE_ROOT_ID)
    } catch (err) {
      ElMessage.error(err instanceof Error ? err.message : '移动失败，请稍后再试')
    } finally {
      moveSubmitting.value = false
    }
  }

  /** 批量设权限 */
  async function handleBatchSubmit(permission: Permission): Promise<void> {
    const ids = deps.selectedIds()
    if (ids.length === 0) return
    try {
      await mutations.saveBatchPermission(ids, permission)
      batchVisible.value = false
    } catch {
      // 错误提示已在 composable 内处理
    }
  }

  /** 批量权限对话框要展示的节点 */
  const batchNodes = computed(() =>
    deps
      .selectedIds()
      .map((id) => deps.items().find((i) => i.id === id))
      .filter((n): n is DriveNodeAdmin => n !== undefined),
  )

  return {
    // 状态
    nameVisible,
    nameMode,
    nameTarget,
    nameSubmitting,
    nameFieldError,
    uploadVisible,
    deleteVisible,
    deleteTarget,
    deleteStats,
    deleteCounting,
    deleteSubmitting,
    deleteReferences,
    deleteReferencesLoading,
    batchVisible,
    batchNodes,
    moveVisible,
    moveTarget,
    moveSubmitting,
    permissionSaving,
    // 打开
    openCreateDialog,
    openRenameDialog,
    openBatchDialog,
    openMoveDialog,
    openDeleteDialog,
    // 提交
    handleNameSubmit,
    handleDeleteConfirm,
    handleSavePermission,
    handleMoveSubmit,
    handleMoveToPublic,
    handleBatchSubmit,
  }
}
