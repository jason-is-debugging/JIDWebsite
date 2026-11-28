<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import DriveTree from '@/components/common/DriveTree.vue'
import DriveBreadcrumb from '@/components/common/DriveBreadcrumb.vue'
import DriveAdminTable from '@/components/admin/DriveAdminTable.vue'
import PermissionPanel from '@/components/admin/PermissionPanel.vue'
import DriveUploadDialog from '@/components/admin/DriveUploadDialog.vue'
import DriveDeleteDialog from '@/components/admin/DriveDeleteDialog.vue'
import DriveNameDialog from '@/components/admin/DriveNameDialog.vue'
import DrivePermissionBatchDialog from '@/components/admin/DrivePermissionBatchDialog.vue'
import DriveMoveDialog from '@/components/admin/DriveMoveDialog.vue'
import { getAdminTree } from '@/api/driveAdmin'
import { useDriveAdminMutations } from '@/composables/useDriveAdminMutations'
import { useDriveAdminDialogs } from '@/composables/useDriveAdminDialogs'
import { useDriveAdminData } from '@/composables/useDriveAdminData'
import { useMediaQuery } from '@/composables/useMediaQuery'
import { DRIVE_ROOT_ID } from '@/utils/driveConstants'
import type { DriveNodeAdmin, DriveTreeNode } from '@/types/drive'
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
 * ⚠️ **这个文件只留「布局 + 交互编排」**：
 *    - 数据加载 → `useDriveAdminData`
 *    - 五个对话框的状态与提交 → `useDriveAdminDialogs`
 *    - 写操作（新建 / 删除 / 改权限 / 移动）→ `useDriveAdminMutations`
 *    摊在页面里会让页面超过 300 行的项目约定上限。
 */

/** 根节点 ID —— 契约 §2.2 固定为 1 */
const ROOT_ID = DRIVE_ROOT_ID

const route = useRoute()
const router = useRouter()
const mutations = useDriveAdminMutations()

/** 移动端判定 —— <768px */
const isMobile = useMediaQuery('(max-width: 767px)')
/** 桌面判定 —— ≥1280px 才放得下 320px 权限面板 */
const isWide = useMediaQuery('(min-width: 1280px)')

/** 移动端 Tab：目录 / 文件 / 权限 */
type MobileTab = 'tree' | 'list' | 'perm'
const mobileTab = ref<MobileTab>('list')

/** 权限面板抽屉（<1280px） */
const panelDrawerVisible = ref(false)

/** 已选中的节点 ID 列表（批量权限） */
const selectedIds = ref<number[]>([])

/* ---------------- 数据 ---------------- */

const {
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
  refreshAfterMutation,
  selectNode,
} = useDriveAdminData()

/* ---------------- 对话框 ---------------- */

/**
 * 五个对话框的开关状态与提交逻辑
 *
 * ⚠️ **纯搬移** —— 原先这些 ref 与 handler 都摊在页面文件里，
 *    把页面撑到 666 行（项目约定上限 300 行）。
 */
const dialogs = useDriveAdminDialogs({
  mutations,
  currentDirId: () => currentDirId.value,
  currentDirPath: () => currentDirPath.value,
  items: () => items.value,
  selectedIds: () => selectedIds.value,
  detail: () => detail.value,
  onDeleted: (node) => {
    // 若删的是当前目录 → 回到父目录
    if (currentDirId.value === node.id) {
      currentDirId.value = node.parentId ?? ROOT_ID
    }
  },
  onSelectionCleared: () => {
    // 若删的是选中的节点 → 清空选中
    if (selectedNodeId.value !== null) {
      selectedNodeId.value = null
      detail.value = null
    }
  },
})

/**
 * 解构对话框的状态与提交函数
 *
 * ⚠️ **为什么要解构** —— 模板里写 `dialogs.nameVisible.value` 能跑，
 *    但 Vue 模板只对**顶层** setup 返回值做 ref 自动解包，
 *    嵌套在对象里的 ref 必须手写 `.value`。
 */
const {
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
  batchVisible,
  batchNodes,
  moveVisible,
  moveTarget,
  moveSubmitting,
  permissionSaving,
  openCreateDialog,
  openBatchDialog,
  openRenameDialog,
  openMoveDialog,
  openDeleteDialog,
  handleNameSubmit,
  handleDeleteConfirm,
  handleSavePermission,
  handleMoveSubmit,
  handleBatchSubmit,
} = dialogs

/** 「移到公开目录」的一步动作 —— 见 `useDriveAdminDialogs` */
const moveToPublic = dialogs.handleMoveToPublic

/* ---------------- 交互编排 ---------------- */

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
async function handleSelect(nodeId: number): Promise<void> {
  await selectNode(nodeId)
  if (isMobile.value) mobileTab.value = 'perm'
}

/** 列表行单击 —— 选中 */
function handleRowClick(node: DriveNodeAdmin): void {
  void handleSelect(node.id)
}

/** 列表行双击 —— 目录进入 */
function handleEnter(node: DriveNodeAdmin): void {
  if (node.kind === 'dir') enterDirectory(node.id)
}

/** 面包屑跳级 */
function handleNavigate(id: number): void {
  void handleSelect(id)
  enterDirectory(id)
}

/** 后台树接口 */
const treeApi = (parentId: number) => getAdminTree(parentId)

/** 跳到某个节点 —— 祖先链或阻断者 */
function handleJumpTo(nodeId: number): void {
  void handleSelect(nodeId)
  if (!isWide.value) panelDrawerVisible.value = true
}

/** 行内操作 */
async function handleAction(
  node: DriveNodeAdmin,
  action: 'rename' | 'move' | 'move-to-public' | 'download' | 'delete',
): Promise<void> {
  if (action === 'rename') {
    openRenameDialog(node)
    return
  }
  if (action === 'move') {
    openMoveDialog(node)
    return
  }
  if (action === 'move-to-public') {
    await moveToPublic(node)
    return
  }
  if (action === 'delete') {
    await openDeleteDialog(node)
  }
}

/**
 * 批量设权限 —— 成功后清空选中
 *
 * ⚠️ 勾选状态留在页面上会让管理员以为「这些还没改」 ——
 *    权限已经改完了，勾选只是没清。
 */
async function handleBatchSubmitWithReset(permission: Permission): Promise<void> {
  await handleBatchSubmit(permission)
  selectedIds.value = []
}

/**
 * 「移到公开目录」—— 权限面板警告区的出路按钮
 *
 * ⚠️ **一步到位，不开对话框**（UI 设计 §3.3.2 组合 5）：
 *    根目录恒为公开（契约 §2.2），所以 `parent_id = 1` 就是「移到公开目录」。
 *    与列表操作列的「移到公开目录」是**同一个动作**，两条入口。
 */
async function handleMoveToPublic(node: DriveNodeAdmin): Promise<void> {
  await moveToPublic(node)
}

/** 上传完成 */
async function handleUploadDone(node: DriveNodeAdmin): Promise<void> {
  mutations.notifyUpload(node)
  await refreshAfterMutation()
}

// 把列表与刷新回调交给 composable —— 它需要列表里的 size 来算删除统计
watch(items, () => mutations.bindList(items.value))
mutations.bindRefresh(refreshAfterMutation)

/**
 * 首次挂载 —— 从 URL 读当前目录
 *
 * ⚠️ **只设 `currentDirId`，不直接调 `loadChildren`** ——
 *    设值会触发下面的 `watch(currentDirId)`，那里已经会加载。
 *    两边都调 → 深链进来时列表接口被调**两次**（同一个 id，白跑一轮）。
 */
onMounted(() => {
  const raw = route.query.dir
  const id = Number.parseInt(typeof raw === 'string' ? raw : '', 10)
  if (Number.isInteger(id) && id > 0) {
    // 与初值相同 → watch 不会触发 → 这里必须自己加载一次
    if (id === currentDirId.value) {
      void loadChildren(currentDirId.value)
      void loadCurrentDir(currentDirId.value)
    } else {
      currentDirId.value = id
    }
  } else {
    void loadChildren(currentDirId.value)
    void loadCurrentDir(currentDirId.value)
  }
})

// 当前目录变化 → 刷新列表 + 当前目录的路径与面包屑
watch(currentDirId, (id) => {
  void loadChildren(id)
  void loadCurrentDir(id)
})
</script>
<template>
  <div class="drive-admin-view">
    <!--
      移动端底部 Tab（UI 设计 §6.2：吸底 Tab，高 48px）

      ⚠️ **DOM 顺序不变** —— Tab 在内容之上，视觉位置靠 CSS 的 flex `order` 挪到末尾，
         再用 `position: sticky; bottom: 0` 吸底（见 driveAdminView.css）。
         改 DOM 顺序会让读屏顺序与视觉顺序不一致。
    -->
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
          :saving="permissionSaving"
          @save="handleSavePermission"
          @jump-to="handleJumpTo"
          @move-to-public="handleMoveToPublic"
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
          :saving="permissionSaving"
          @save="handleSavePermission"
          @jump-to="handleJumpTo"
          @move-to-public="handleMoveToPublic"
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
      @submit="handleBatchSubmitWithReset"
    />

    <!-- 通用移动 —— 管理员自己挑目标目录 -->
    <DriveMoveDialog
      v-model="moveVisible"
      :node="moveTarget"
      :submitting="moveSubmitting"
      @submit="handleMoveSubmit"
    />
  </div>
</template>


<style scoped src="./driveAdminView.css"></style>
