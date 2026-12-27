<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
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
import DriveSearchBox from '@/components/common/DriveSearchBox.vue'
import DrivePreviewModal from '@/components/front/DrivePreviewModal.vue'
import DriveMarkdownEditorDialog from '@/components/admin/DriveMarkdownEditorDialog.vue'
import DriveMediaDirsDialog from '@/components/admin/DriveMediaDirsDialog.vue'
import { getAdminTree } from '@/api/driveAdmin'
import { searchAdminDrive } from '@/api/phaseFour'
import { useDriveAdminMutations } from '@/composables/useDriveAdminMutations'
import { useDriveAdminDialogs } from '@/composables/useDriveAdminDialogs'
import { useDriveAdminData } from '@/composables/useDriveAdminData'
import { useMediaQuery } from '@/composables/useMediaQuery'
import { DRIVE_ROOT_ID } from '@/utils/driveConstants'
import { ApiCode, ApiError } from '@/types/common'
import type { DriveNodeAdmin, DriveNodeDetail, DriveTreeNode, PublicDriveNode } from '@/types/drive'
import type { DriveSearchHit } from '@/types/phaseFour'
import type { Permission } from '@/types/enums'

/**
 * 后台网盘管理页
 *
 * 三栏：目录树 / 内容列表 / 权限面板。
 * ⚠️ 本页只留「布局 + 交互编排」，数据 / 对话框 / 写操作在 composable 中。
 */

const ROOT_ID = DRIVE_ROOT_ID
const route = useRoute()
const router = useRouter()
const mutations = useDriveAdminMutations()
const isMobile = useMediaQuery('(max-width: 767px)')
const isWide = useMediaQuery('(min-width: 1280px)')

type DriveRowAction = 'rename' | 'move' | 'move-to-public' | 'download' | 'delete' | 'edit-md' | 'preview'
type MobileTab = 'tree' | 'list' | 'perm'
const mobileTab = ref<MobileTab>('list')
const panelDrawerVisible = ref(false)
const selectedIds = ref<number[]>([])

/** N-12：内容区视图模式 */
const viewMode = ref<'list' | 'grid'>('list')
/** N-13：下载次数（节点 ID → 次数）；后端未返回时显示 0 */
const downloadCounts = ref<Record<number, number>>({})
/** 预览与 Markdown 编辑弹窗 */
const previewNode = ref<PublicDriveNode | null>(null)
const markdownEditorVisible = ref(false)
const markdownTarget = ref<DriveNodeDetail | null>(null)
const mediaDirsVisible = ref(false)
/** 搜索结果 / 深链高亮 */
function parseQueryId(raw: unknown): number | null {
  const id = Number.parseInt(typeof raw === 'string' ? raw : '', 10)
  return Number.isInteger(id) && id > 0 ? id : null
}

const highlightedId = ref<number | null>(parseQueryId(route.query.highlight))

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

const dialogs = useDriveAdminDialogs({
  mutations,
  currentDirId: () => currentDirId.value,
  currentDirPath: () => currentDirPath.value,
  items: () => items.value,
  selectedIds: () => selectedIds.value,
  detail: () => detail.value,
  onDeleted: (node) => {
    if (currentDirId.value === node.id) {
      currentDirId.value = node.parentId ?? ROOT_ID
    }
  },
  onSelectionCleared: () => {
    if (selectedNodeId.value !== null) {
      selectedNodeId.value = null
      detail.value = null
    }
  },
})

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
  deleteReferences,
  deleteReferencesLoading,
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

const { handleMoveToPublic } = dialogs

/* ---------------- 交互编排 ---------------- */

function enterDirectory(dirId: number): void {
  currentDirId.value = dirId
  selectedIds.value = []
  void router.replace({ name: 'admin-drive', query: { dir: String(dirId) } })
}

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

/** 树节点拖拽移动（N-09）—— 复用现有移动接口 */
async function handleTreeMove(sourceId: number, targetParentId: number): Promise<void> {
  try {
    await mutations.move(sourceId, targetParentId)
  } catch {
    // 错误提示已在 mutations 层处理
  }
}

async function handleSelect(nodeId: number): Promise<void> {
  await selectNode(nodeId)
  if (isMobile.value) mobileTab.value = 'perm'
}

function handleRowClick(node: DriveNodeAdmin): void {
  void handleSelect(node.id)
}

function handleEnter(node: DriveNodeAdmin): void {
  if (node.kind === 'dir') enterDirectory(node.id)
}

function handleNavigate(id: number): void {
  void handleSelect(id)
  enterDirectory(id)
}

const treeApi = (parentId: number) => getAdminTree(parentId)

function handleJumpTo(nodeId: number): void {
  void handleSelect(nodeId)
  if (!isWide.value) panelDrawerVisible.value = true
}

/** 搜索结果定位 —— 切到所在目录并高亮（N-02） */
async function handleSearchLocate(hit: DriveSearchHit): Promise<void> {
  highlightedId.value = hit.id
  const parentId = hit.parentId ?? ROOT_ID
  if (parentId !== currentDirId.value) {
    currentDirId.value = parentId
    void router.replace({ name: 'admin-drive', query: { dir: String(parentId), highlight: String(hit.id) } })
  }
  if (isMobile.value) mobileTab.value = 'list'
}

/** 行内操作 —— 预览 / MD 编辑 / 重命名 / 移动 / 删除 */
async function handleAction(node: DriveNodeAdmin, action: DriveRowAction): Promise<void> {
  if (action === 'rename') {
    openRenameDialog(node)
    return
  }
  if (action === 'move') {
    openMoveDialog(node)
    return
  }
  if (action === 'move-to-public') {
    await handleMoveToPublic(node)
    return
  }
  if (action === 'delete') {
    await openDeleteDialog(node)
    return
  }
  if (action === 'preview') {
    previewNode.value = toPublicNode(node)
    return
  }
  if (action === 'edit-md') {
    markdownTarget.value = await fetchNodeDetail(node.id)
    markdownEditorVisible.value = true
  }
}

function toPublicNode(node: DriveNodeAdmin): PublicDriveNode {
  return {
    id: node.id,
    parentId: node.parentId,
    name: node.name,
    kind: node.kind,
    size: node.size,
    mime: node.mime,
    createdAt: node.createdAt,
    updatedAt: node.updatedAt,
  }
}

async function fetchNodeDetail(id: number): Promise<DriveNodeDetail> {
  try {
    const { getAdminNode } = await import('@/api/driveAdmin')
    return await getAdminNode(id)
  } catch {
    throw new ApiError(ApiCode.RESOURCE_NOT_VISIBLE, '文件不存在或不可访问')
  }
}

async function handleBatchSubmitWithReset(permission: Permission): Promise<void> {
  await handleBatchSubmit(permission)
  selectedIds.value = []
}

async function handleUploadDone(node: DriveNodeAdmin): Promise<void> {
  mutations.notifyUpload(node)
  await refreshAfterMutation()
}

async function handleMediaDirsDone(): Promise<void> {
  await mutations.createMediaDirs()
}

watch(items, (list) => {
  mutations.bindList(list)
  const counts: Record<number, number> = {}
  for (const item of list) {
    if (item.downloadCount !== undefined) counts[item.id] = item.downloadCount
  }
  downloadCounts.value = counts
})
mutations.bindRefresh(refreshAfterMutation)

onMounted(() => {
  const dirId = parseQueryId(route.query.dir)
  if (dirId !== null && dirId !== currentDirId.value) {
    currentDirId.value = dirId
    return
  }
  void loadChildren(currentDirId.value)
  void loadCurrentDir(currentDirId.value)
})

watch(currentDirId, (id) => {
  highlightedId.value = null
  void loadChildren(id)
  void loadCurrentDir(id)
})
</script>

<template>
  <div class="drive-admin-view">
    <div v-if="isMobile" class="drive-admin-view__tabs">
      <button type="button" class="drive-admin-view__tab"
        :class="{ 'drive-admin-view__tab--on': mobileTab === 'tree' }" @click="mobileTab = 'tree'">目录</button>
      <button type="button" class="drive-admin-view__tab"
        :class="{ 'drive-admin-view__tab--on': mobileTab === 'list' }" @click="mobileTab = 'list'">文件</button>
      <button type="button" class="drive-admin-view__tab"
        :class="{ 'drive-admin-view__tab--on': mobileTab === 'perm' }" @click="mobileTab = 'perm'">权限</button>
    </div>

    <div class="drive-admin-view__body">
      <aside v-show="!isMobile || mobileTab === 'tree'" class="drive-admin-view__tree">
        <DriveTree
          mode="admin"
          :tree-api="treeApi"
          title="网盘"
          subtitle="全部文件"
          draggable
          @node-click="handleTreeClick"
          @move="handleTreeMove"
        />
      </aside>

      <main v-show="!isMobile || mobileTab === 'list'" class="drive-admin-view__main">
        <div class="drive-admin-view__actions">
          <el-button type="primary" @click="openCreateDialog">新建文件夹</el-button>
          <el-button @click="uploadVisible = true">上传文件</el-button>
          <el-button @click="mediaDirsVisible = true">一键建媒体目录</el-button>
          <el-tooltip content="请先选择节点" :disabled="selectedIds.length > 0">
            <span>
              <el-button :disabled="selectedIds.length === 0" @click="openBatchDialog">
                批量设权限
              </el-button>
            </span>
          </el-tooltip>
          <div class="drive-admin-view__view-switch" role="group" aria-label="视图切换">
            <button
              type="button"
              :class="{ 'drive-admin-view__view--on': viewMode === 'list' }"
              @click="viewMode = 'list'"
            >
              列表
            </button>
            <button
              type="button"
              :class="{ 'drive-admin-view__view--on': viewMode === 'grid' }"
              @click="viewMode = 'grid'"
            >
              网格
            </button>
          </div>
          <span v-if="selectedIds.length > 0" class="drive-admin-view__selected">
            已选 {{ selectedIds.length }} 项
          </span>
        </div>

        <div class="drive-admin-view__search">
          <DriveSearchBox
            :search="searchAdminDrive"
            placeholder="搜索文件名"
            @locate="handleSearchLocate"
            @error="(msg) => ElMessage.warning(msg)"
          />
        </div>

        <DriveBreadcrumb
          :ancestors="ancestors"
          :current-name="currentName"
          @navigate="handleNavigate"
        />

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
            :view-mode="viewMode"
            :download-counts="downloadCounts"
            :highlighted-id="highlightedId"
            @selection-change="selectedIds = $event"
            @row-click="handleRowClick"
            @enter="handleEnter"
            @action="handleAction"
          />
        </div>
      </main>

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

    <DriveNameDialog
      v-model="nameVisible"
      :mode="nameMode"
      :initial-name="nameTarget?.name"
      :target-path="currentDirPath"
      :submitting="nameSubmitting"
      :field-error="nameFieldError"
      @submit="handleNameSubmit"
    />

    <DriveUploadDialog
      v-model="uploadVisible"
      :target-dir-id="currentDirId"
      :target-path="currentDirPath"
      @done="handleUploadDone"
    />

    <DriveDeleteDialog
      v-model="deleteVisible"
      :node="deleteTarget"
      :stats="deleteStats"
      :counting="deleteCounting"
      :deleting="deleteSubmitting"
      :references="deleteReferences"
      :references-loading="deleteReferencesLoading"
      @confirm="handleDeleteConfirm"
    />

    <DrivePermissionBatchDialog
      v-model="batchVisible"
      :nodes="batchNodes"
      @submit="handleBatchSubmitWithReset"
    />

    <DriveMoveDialog
      v-model="moveVisible"
      :node="moveTarget"
      :submitting="moveSubmitting"
      @submit="handleMoveSubmit"
    />

    <DrivePreviewModal
      v-model="previewNode"
      :siblings="items.map(toPublicNode).filter((i) => i.kind === 'file')"
      :preview-api="fetchNodeDetail"
    />

    <DriveMarkdownEditorDialog
      v-model="markdownEditorVisible"
      :node="markdownTarget"
      @saved="refreshAfterMutation"
    />

    <DriveMediaDirsDialog
      v-model="mediaDirsVisible"
      @done="handleMediaDirsDone"
    />
  </div>
</template>

<style scoped src="./driveAdminView.css"></style>
