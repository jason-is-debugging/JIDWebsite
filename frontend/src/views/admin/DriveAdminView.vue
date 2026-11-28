<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import DriveTree from '@/components/common/DriveTree.vue'
import DriveBreadcrumb from '@/components/common/DriveBreadcrumb.vue'
import DriveAdminTable from '@/components/admin/DriveAdminTable.vue'
import PermissionPanel from '@/components/admin/PermissionPanel.vue'
import DriveUploadDialog from '@/components/admin/DriveUploadDialog.vue'
import DriveDeleteDialog from '@/components/admin/DriveDeleteDialog.vue'
import DriveNameDialog from '@/components/admin/DriveNameDialog.vue'
import DrivePermissionBatchDialog from '@/components/admin/DrivePermissionBatchDialog.vue'
import DriveMoveDialog from '@/components/admin/DriveMoveDialog.vue'
import { getAdminChildren, getAdminNode, getAdminTree } from '@/api/driveAdmin'
import { useDriveAdminStore } from '@/stores/driveAdmin'
import { useDriveAdminMutations } from '@/composables/useDriveAdminMutations'
import { useMediaQuery } from '@/composables/useMediaQuery'
import type { DeleteStats } from '@/utils/driveTree'
import type { DriveAncestor, DriveNodeAdmin, DriveNodeDetail, DriveTreeNode } from '@/types/drive'
import type { Permission } from '@/types/enums'

/**
 * 后台网盘管理页
 *
 * 三栏：目录树 / 内容列表 / 权限面板。
 *
 * ⚠️ **`selectedNodeId` 与 `currentDirId` 是两个独立状态**（UI 设计 §3.2）：
 *    - `selectedNodeId` → 权限面板的目标（**可以是文件**）
 *    - `currentDirId` → 右侧列表当前显示的目录
 *    后台点文件是**选中**而不是跳转 —— 管理员常要改单个文件的权限标记。
 *
 * ⚠️ 写操作（新建 / 删除 / 改权限 / 移动）都在 `useDriveAdminMutations` 里 ——
 *    它们共用「变更后刷新列表与树」这套逻辑，摊在页面里会让页面爆到 800 行。
 */

/** 根节点 ID —— 契约 §2.2 固定为 1 */
const ROOT_ID = 1

const route = useRoute()
const router = useRouter()
const adminStore = useDriveAdminStore()
const mutations = useDriveAdminMutations()

/** 移动端判定 —— <768px */
const isMobile = useMediaQuery('(max-width: 767px)')
/** 桌面判定 —— ≥1280px 才放得下 320px 权限面板 */
const isWide = useMediaQuery('(min-width: 1280px)')

/** 移动端 Tab：目录 / 文件 / 权限 */
type MobileTab = 'tree' | 'list' | 'perm'
const mobileTab = ref<MobileTab>('list')

/** 当前列表所在目录 */
const currentDirId = ref(ROOT_ID)

/** 权限面板的目标节点（选中态） */
const selectedNodeId = ref<number | null>(null)

/** 选中的节点详情 —— 权限面板的数据源 */
const detail = ref<DriveNodeDetail | null>(null)

/** 内容列表 */
const items = ref<DriveNodeAdmin[]>([])

/** 祖先链 */
const ancestors = ref<DriveAncestor[]>([])

/** 当前目录名 */
const currentName = ref('根目录')

/** 列表加载中 */
const loading = ref(false)

/** 列表错误 */
const listError = ref('')

/** 详情加载中 */
const detailLoading = ref(false)

/** 已选中的节点 ID 列表（批量权限） */
const selectedIds = ref<number[]>([])

/** 请求序号 —— 丢弃过期响应，避免快速切换目录时显示错乱 */
let requestSeq = 0

/** 加载当前目录的内容列表 */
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
 * 加载节点详情 —— 权限面板 + 面包屑 ancestors
 *
 * ⚠️ 一次请求两个用途：详情本来就该调，面包屑的祖先链顺带就有了。
 */
async function loadDetail(nodeId: number): Promise<void> {
  detailLoading.value = true
  try {
    const res = await getAdminNode(nodeId)
    detail.value = res
    ancestors.value = res.ancestors
    // 后台详情是扁平的 DriveNodeDetail —— 节点字段直接铺在顶层，没有 node 包装层
    currentName.value = res.name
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
  // 权限面板重新拉 —— 目标节点自身的生效值也变了
  if (selectedNodeId.value !== null) {
    await loadDetail(selectedNodeId.value)
  }
}

/** 进入目录 */
function enterDirectory(dirId: number): void {
  currentDirId.value = dirId
  selectedIds.value = []
  void router.replace({ name: 'admin-drive', query: { dir: String(dirId) } })
}

/**
 * 树节点点击 —— UI 决策 D22
 *
 * 后台点目录 → 进入；后台点文件 → **选中**（不跳转），
 * 但右侧列表定位到父目录。
 */
function handleTreeClick(node: DriveTreeNode): void {
  if (node.kind === 'dir') {
    void selectNode(node.id)
    enterDirectory(node.id)
    return
  }
  // 文件：选中，列表定位到父目录
  void selectNode(node.id)
  currentDirId.value = node.parentId ?? ROOT_ID
}

/** 选中节点 —— 权限面板的目标 */
async function selectNode(nodeId: number): Promise<void> {
  selectedNodeId.value = nodeId
  await loadDetail(nodeId)
  if (isMobile.value) mobileTab.value = 'perm'
}

/** 列表行单击 —— 选中 */
function handleRowClick(node: DriveNodeAdmin): void {
  void selectNode(node.id)
}

/** 列表行双击 —— 目录进入 */
function handleEnter(node: DriveNodeAdmin): void {
  if (node.kind === 'dir') enterDirectory(node.id)
}

/** 面包屑跳级 */
function handleNavigate(id: number): void {
  void selectNode(id)
  enterDirectory(id)
}

/** 后台树接口 */
const treeApi = (parentId: number) => getAdminTree(parentId)

/* ---------------- 对话框开关 ---------------- */

/** 新建 / 重命名对话框 */
const nameVisible = ref(false)
const nameMode = ref<'create' | 'rename'>('create')
const nameTarget = ref<DriveNodeAdmin | null>(null)
const nameSubmitting = ref(false)
const nameFieldError = ref('')

/** 上传对话框 */
const uploadVisible = ref(false)

/** 删除对话框 */
const deleteVisible = ref(false)
const deleteTarget = ref<DriveNodeAdmin | null>(null)
const deleteStats = ref<DeleteStats | null>(null)
const deleteCounting = ref(false)
const deleteSubmitting = ref(false)

/** 批量权限对话框 */
const batchVisible = ref(false)

/** 移动对话框（组合 5 的「移到公开目录」） */
const moveVisible = ref(false)
const moveTarget = ref<DriveNodeAdmin | null>(null)
const moveSubmitting = ref(false)

/** 权限面板抽屉（<1280px） */
const panelDrawerVisible = ref(false)

/* ---------------- 操作 ---------------- */

/** 当前目录的完整路径 —— 面包屑的最后一环 */
const currentDirPath = computed(() => {
  // 后台详情是扁平的 DriveNodeDetail（没有 node 包装层）
  const self = detail.value?.path ?? ''
  if (self) return self
  return ancestors.value.map((a) => a.path).filter(Boolean).join('/')
})

/** 批量权限对话框要展示的节点 */
const batchNodes = computed(() =>
  selectedIds.value
    .map((id) => items.value.find((i) => i.id === id))
    .filter((n): n is DriveNodeAdmin => n !== undefined),
)

/** 打开新建文件夹对话框 */
function openCreateDialog(): void {
  nameMode.value = 'create'
  nameTarget.value = null
  nameFieldError.value = ''
  nameVisible.value = true
}

/** 打开批量权限对话框 */
function openBatchDialog(): void {
  if (selectedIds.value.length === 0) return
  batchVisible.value = true
}

/** 行内操作 */
async function handleAction(
  node: DriveNodeAdmin,
  action: 'rename' | 'move' | 'download' | 'delete',
): Promise<void> {
  if (action === 'rename') {
    nameMode.value = 'rename'
    nameTarget.value = node
    nameFieldError.value = ''
    nameVisible.value = true
    return
  }
  if (action === 'move') {
    moveTarget.value = node
    moveVisible.value = true
    return
  }
  if (action === 'delete') {
    await openDeleteDialog(node)
  }
}

/** 提交名称 —— 新建或重命名 */
async function handleNameSubmit(name: string): Promise<void> {
  nameSubmitting.value = true
  nameFieldError.value = ''
  try {
    if (nameMode.value === 'create') {
      await mutations.createFolder(currentDirId.value, name)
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

/**
 * 打开删除对话框
 *
 * ⚠️ **先确保子树已完整加载** —— 否则统计会偏小。
 *    加载期间显示「正在统计…」并禁用确认按钮。
 */
async function openDeleteDialog(node: DriveNodeAdmin): Promise<void> {
  deleteTarget.value = node
  deleteStats.value = null
  deleteVisible.value = true
  deleteCounting.value = true
  try {
    deleteStats.value = await mutations.statsFor(node)
  } finally {
    deleteCounting.value = false
  }
}

/** 确认删除 */
async function handleDeleteConfirm(): Promise<void> {
  const node = deleteTarget.value
  if (!node) return
  deleteSubmitting.value = true
  try {
    await mutations.remove(node.id, deleteStats.value?.fileCount ?? null, () => {
      // 若删的是当前目录 → 回到父目录
      if (currentDirId.value === node.id) {
        currentDirId.value = node.parentId ?? ROOT_ID
      }
      // 若删的是选中的节点 → 清空选中
      if (selectedNodeId.value === node.id) {
        selectedNodeId.value = null
        detail.value = null
      }
      deleteVisible.value = false
    })
  } catch (err) {
    ElMessage.error(err instanceof Error ? err.message : '删除失败，请稍后再试')
  } finally {
    deleteSubmitting.value = false
  }
}

/** 保存权限 */
async function handleSavePermission(permission: Permission): Promise<void> {
  const target = detail.value
  if (!target) return
  try {
    await mutations.savePermission(target.id, permission)
  } catch (err) {
    ElMessage.error(err instanceof Error ? err.message : '保存失败，请稍后再试')
  }
}

/** 跳到某个节点 —— 祖先链或阻断者 */
function handleJumpTo(nodeId: number): void {
  void selectNode(nodeId)
  if (!isWide.value) panelDrawerVisible.value = true
}

/** 「移到公开目录」—— 打开移动对话框 */
function handleMoveAway(node: DriveNodeDetail): void {
  moveTarget.value = node
  moveVisible.value = true
}

/** 提交移动 */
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

/** 批量设权限 */
async function handleBatchSubmit(permission: Permission): Promise<void> {
  if (selectedIds.value.length === 0) return
  try {
    await mutations.saveBatchPermission(selectedIds.value, permission)
    batchVisible.value = false
    selectedIds.value = []
  } catch {
    // 错误提示已在 composable 内处理
  }
}

/** 上传完成 */
async function handleUploadDone(node: DriveNodeAdmin): Promise<void> {
  mutations.notifyUpload(node)
  await refreshAfterMutation()
}

// 把列表与刷新回调交给 composable —— 它需要列表里的 size 来算删除统计
watch(items, () => mutations.bindList(items.value))
mutations.bindRefresh(refreshAfterMutation)

onMounted(async () => {
  const raw = route.query.dir
  const id = Number.parseInt(typeof raw === 'string' ? raw : '', 10)
  if (Number.isInteger(id) && id > 0) currentDirId.value = id
  await loadChildren(currentDirId.value)
})

// 当前目录变化 → 刷新列表
watch(currentDirId, (id) => {
  void loadChildren(id)
})
</script>
<template>
  <div class="drive-admin-view">
    <!-- 移动端底部 Tab -->
    <div v-if="isMobile" class="drive-admin-view__tabs">
      <button
        type="button"
        class="drive-admin-view__tab"
        :class="{ 'drive-admin-view__tab--on': mobileTab === 'tree' }"
        @click="mobileTab = 'tree'"
      >
        目录
      </button>
      <button
        type="button"
        class="drive-admin-view__tab"
        :class="{ 'drive-admin-view__tab--on': mobileTab === 'list' }"
        @click="mobileTab = 'list'"
      >
        文件
      </button>
      <button
        type="button"
        class="drive-admin-view__tab"
        :class="{ 'drive-admin-view__tab--on': mobileTab === 'perm' }"
        @click="mobileTab = 'perm'"
      >
        权限
      </button>
    </div>

    <div class="drive-admin-view__body">
      <!-- 左：目录树 -->
      <aside
        v-show="!isMobile || mobileTab === 'tree'"
        class="drive-admin-view__tree"
      >
        <DriveTree
          mode="admin"
          :tree-api="treeApi"
          title="网盘"
          subtitle="全部文件"
          @node-click="handleTreeClick"
        />
      </aside>

      <!-- 中：内容列表 -->
      <main
        v-show="!isMobile || mobileTab === 'list'"
        class="drive-admin-view__main"
      >
        <!-- 操作条 -->
        <div class="drive-admin-view__actions">
          <el-button type="primary" @click="openCreateDialog">新建文件夹</el-button>
          <el-button @click="uploadVisible = true">上传文件</el-button>
          <el-tooltip content="请先选择节点" :disabled="selectedIds.length > 0">
            <span>
              <el-button :disabled="selectedIds.length === 0" @click="openBatchDialog">
                批量设权限
              </el-button>
            </span>
          </el-tooltip>
          <span v-if="selectedIds.length > 0" class="drive-admin-view__selected">
            已选 {{ selectedIds.length }} 项
          </span>
        </div>

        <!-- 面包屑 -->
        <DriveBreadcrumb
          :ancestors="ancestors"
          :current-name="currentName"
          @navigate="handleNavigate"
        />

        <!-- 内容 -->
        <div class="drive-admin-view__content">
          <div v-if="loading" class="drive-admin-view__skeleton">
            <span v-for="row in 8" :key="row" class="drive-admin-view__skeleton-row" />
          </div>

          <div v-else-if="listError" class="drive-admin-view__error">
            <p class="drive-admin-view__error-text">{{ listError }}</p>
            <el-button type="primary" @click="loadChildren(currentDirId)">重新加载</el-button>
          </div>

          <DriveAdminTable
            v-else
            :items="items"
            :selected-ids="selectedIds"
            :current-dir-id="currentDirId"
            @selection-change="selectedIds = $event"
            @row-click="handleRowClick"
            @enter="handleEnter"
            @action="handleAction"
          />
        </div>
      </main>

      <!-- 右：权限面板 —— ≥1280px 固定侧栏，否则抽屉 -->
      <aside v-if="isWide" class="drive-admin-view__panel">
        <PermissionPanel
          :detail="detail"
          :loading="detailLoading"
          @save="handleSavePermission"
          @jump-to="handleJumpTo"
          @move-away="handleMoveAway"
        />
      </aside>

      <el-drawer
        v-else
        v-model="panelDrawerVisible"
        title="权限"
        direction="rtl"
        :size="isMobile ? '100%' : '360px'"
      >
        <PermissionPanel
          :detail="detail"
          :loading="detailLoading"
          @save="handleSavePermission"
          @jump-to="handleJumpTo"
          @move-away="handleMoveAway"
        />
      </el-drawer>
    </div>

    <!-- 新建 / 重命名 -->
    <DriveNameDialog
      v-model="nameVisible"
      :mode="nameMode"
      :initial-name="nameTarget?.name"
      :target-path="currentDirPath"
      :submitting="nameSubmitting"
      :field-error="nameFieldError"
      @submit="handleNameSubmit"
    />

    <!-- 上传 -->
    <DriveUploadDialog
      v-model="uploadVisible"
      :target-dir-id="currentDirId"
      :target-path="currentDirPath"
      @done="handleUploadDone"
    />

    <!-- 删除确认 -->
    <DriveDeleteDialog
      v-model="deleteVisible"
      :node="deleteTarget"
      :stats="deleteStats"
      :counting="deleteCounting"
      :deleting="deleteSubmitting"
      @confirm="handleDeleteConfirm"
    />

    <!-- 批量权限 -->
    <DrivePermissionBatchDialog
      v-model="batchVisible"
      :nodes="batchNodes"
      @submit="handleBatchSubmit"
    />

    <!-- 移动到公开目录 -->
    <DriveMoveDialog
      v-model="moveVisible"
      :node="moveTarget"
      :submitting="moveSubmitting"
      @submit="handleMoveSubmit"
    />
  </div>
</template>


<style scoped src="./driveAdminView.css"></style>
