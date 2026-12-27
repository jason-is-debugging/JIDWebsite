<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import DriveTree from '@/components/common/DriveTree.vue'
import DriveBreadcrumb from '@/components/common/DriveBreadcrumb.vue'
import DriveFileTable from '@/components/common/DriveFileTable.vue'
import DriveNotFoundPanel from '@/components/front/DriveNotFoundPanel.vue'
import DriveSearchBox from '@/components/common/DriveSearchBox.vue'
import DrivePreviewModal from '@/components/front/DrivePreviewModal.vue'
import { getPublicChildren, getPublicNode, getPublicTree } from '@/api/drive'
import { searchPublicDrive } from '@/api/phaseFour'
import { ApiCode, ApiError } from '@/types/common'
import { normalizeCode } from '@/utils/error'
import { useMediaQuery } from '@/composables/useMediaQuery'
import type { DriveAncestor, DriveTreeNode, PublicDriveNode } from '@/types/drive'
import type { DriveSearchHit } from '@/types/phaseFour'
import { DRIVE_ROOT_ID as ROOT_ID } from '@/utils/driveConstants'

/**
 * 访客网盘页
 *
 * 编排：目录树 + 搜索 + 面包屑 + 内容表 + 预览弹窗。持有当前目录状态。
 * ⚠️ 访客端不出现任何权限 UI（UI 决策 D4），搜索也由服务端剪枝。
 */

const route = useRoute()
const router = useRouter()
const isMobile = useMediaQuery('(max-width: 767px)')

type MobileTab = 'tree' | 'list'
const mobileTab = ref<MobileTab>('list')

const currentDirId = computed(() => {
  const raw = route.query.dir
  const id = Number.parseInt(typeof raw === 'string' ? raw : '', 10)
  return Number.isInteger(id) && id > 0 ? id : ROOT_ID
})

/** 预览目标 —— 由搜索结果或当前目录内文件触发 */
const previewNode = ref<PublicDriveNode | null>(null)
/** 由首页 / 搜索结果深链带来的高亮文件 ID */
const highlightedFileId = ref<number | null>(
  (() => {
    const raw = route.query.highlight
    const id = Number.parseInt(typeof raw === 'string' ? raw : '', 10)
    return Number.isInteger(id) && id > 0 ? id : null
  })(),
)

const currentName = ref('根目录')
const ancestors = ref<DriveAncestor[]>([])
const items = ref<PublicDriveNode[]>([])
const loading = ref(false)
const errorMessage = ref<string | null>(null)
const notFound = ref(false)
const nodeHasChildren = ref<boolean | null>(null)

let requestSeq = 0

async function loadChildren(dirId: number): Promise<void> {
  const seq = ++requestSeq
  loading.value = true
  errorMessage.value = null
  notFound.value = false

  try {
    const res = await getPublicChildren(dirId)
    if (seq !== requestSeq) return
    items.value = res.items
    currentName.value = res.node.name
    nodeHasChildren.value = res.node.hasChildren
  } catch (err) {
    if (seq !== requestSeq) return
    items.value = []
    nodeHasChildren.value = null
    if (err instanceof ApiError && normalizeCode(err.code) === ApiCode.RESOURCE_NOT_VISIBLE) {
      notFound.value = true
    } else {
      errorMessage.value = err instanceof Error ? err.message : '文件列表加载失败'
    }
  } finally {
    if (seq === requestSeq) loading.value = false
  }
}

async function loadAncestors(dirId: number): Promise<void> {
  try {
    const res = await getPublicNode(dirId)
    ancestors.value = res.ancestors
    currentName.value = res.node.name
  } catch {
    ancestors.value = []
  }
}

function enterDirectory(dirId: number): void {
  void router.replace({ name: 'front-drive', query: { dir: String(dirId) } })
  if (isMobile.value) mobileTab.value = 'list'
}

const previewSiblings = computed(() => items.value.filter((i) => i.kind === 'file'))

function handleTreeClick(node: DriveTreeNode): void {
  if (node.kind === 'dir') {
    enterDirectory(node.id)
  } else {
    enterDirectory(node.parentId ?? ROOT_ID)
  }
}

function handleEnter(node: PublicDriveNode): void {
  if (node.kind === 'dir') {
    enterDirectory(node.id)
    return
  }
  previewNode.value = node
}

function handleNavigate(id: number): void {
  enterDirectory(id)
}

function handleTableAction(node: PublicDriveNode, action: 'preview'): void {
  if (action === 'preview') previewNode.value = node
}

function goUp(): void {
  if (window.history.state?.back) {
    router.back()
  } else {
    enterDirectory(ROOT_ID)
  }
}

const emptyKind = computed<'root' | 'dir' | 'pruned'>(() => {
  if (items.value.length > 0) return 'dir'
  if (currentDirId.value === ROOT_ID) return 'root'
  if (nodeHasChildren.value === true) return 'pruned'
  return 'dir'
})

/**
 * 点击搜索结果 —— 跳到所在目录并高亮该文件（N-02）
 *
 * ⚠️ 先切目录（URL 变化触发 loadChildren），再高亮。
 *    如果目标文件就在当前目录，不需要重新加载，直接高亮。
 */
async function handleSearchLocate(hit: DriveSearchHit): Promise<void> {
  const parentId = hit.parentId ?? ROOT_ID
  highlightedFileId.value = hit.id
  if (parentId !== currentDirId.value) {
    await router.replace({ name: 'front-drive', query: { dir: String(parentId), highlight: String(hit.id) } })
  }
  if (isMobile.value) mobileTab.value = 'list'
}

function handleSearchError(): void {
  ElMessage.warning('搜索暂时不可用，请稍后再试')
}

const treeApi = (parentId: number) => getPublicTree(parentId)

onMounted(async () => {
  await Promise.all([
    loadChildren(currentDirId.value),
    loadAncestors(currentDirId.value),
  ])
})

watch(currentDirId, (id) => {
  nodeHasChildren.value = null
  highlightedFileId.value = null
  void loadChildren(id)
  void loadAncestors(id)
})
</script>

<template>
  <div class="drive-view">
    <div v-if="isMobile" class="drive-view__tabs">
      <button
        type="button"
        class="drive-view__tab"
        :class="{ 'drive-view__tab--on': mobileTab === 'tree' }"
        @click="mobileTab = 'tree'"
      >
        目录
      </button>
      <button
        type="button"
        class="drive-view__tab"
        :class="{ 'drive-view__tab--on': mobileTab === 'list' }"
        @click="mobileTab = 'list'"
      >
        文件列表
      </button>
    </div>

    <div class="drive-view__body">
      <aside class="drive-view__tree" :class="{ 'drive-view__tree--mobile': isMobile }">
        <DriveTree
          mode="visitor"
          :tree-api="treeApi"
          title="网盘"
          subtitle="公开文件区"
          @node-click="handleTreeClick"
        />
      </aside>

      <main class="drive-view__main" :class="{ 'drive-view__main--mobile': isMobile }">
        <DriveBreadcrumb
          :ancestors="ancestors"
          :current-name="currentName"
          @navigate="handleNavigate"
        />

        <div class="drive-search-bar">
          <DriveSearchBox
            :search="searchPublicDrive"
            placeholder="搜索公开文件名"
            @locate="handleSearchLocate"
            @error="handleSearchError"
          />
        </div>

        <div class="drive-view__content">
          <DriveNotFoundPanel
            v-if="notFound"
            visible
            @home="enterDirectory(ROOT_ID)"
            @back="goUp"
          />

          <div v-else-if="loading" class="drive-view__skeleton">
            <span v-for="row in 6" :key="row" class="drive-view__skeleton-row" />
          </div>

          <div v-else-if="errorMessage" class="drive-view__error">
            <p class="drive-view__error-text">{{ errorMessage }}</p>
            <el-button type="primary" @click="loadChildren(currentDirId)">重新加载</el-button>
          </div>

          <DriveFileTable
            v-else
            :items="items"
            :empty-kind="emptyKind"
            :highlighted-id="highlightedFileId"
            @enter="handleEnter"
            @action="handleTableAction"
          />
        </div>

        <footer class="drive-view__foot">公开文件支持在线预览与下载</footer>
      </main>
    </div>

    <DrivePreviewModal
      v-model="previewNode"
      :siblings="previewSiblings"
      :preview-api="getPublicNode"
    />
  </div>
</template>

<style scoped>
.drive-view {
  display: flex;
  flex-direction: column;
  height: calc(100vh - var(--layout-header-height));
  min-height: 480px;
}

.drive-view__tabs {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-shrink: 0;
  height: 44px;
  padding: 0 var(--space-4);
  background-color: var(--color-bg-surface);
  border-bottom: 1px solid var(--color-border-lighter);
}

.drive-view__tab {
  flex: 1;
  height: 32px;
  border: none;
  border-radius: var(--radius-md);
  background-color: var(--color-bg-subtle);
  font-size: var(--font-size-caption);
  color: var(--color-text-regular);
  cursor: pointer;
}

.drive-view__tab--on {
  background-color: var(--color-primary);
  color: var(--color-text-inverse);
  font-weight: 500;
}

.drive-view__body {
  flex: 1;
  display: flex;
  min-height: 0;
}

.drive-view__tree {
  width: 260px;
  flex-shrink: 0;
  border-right: 1px solid var(--color-border-lighter);
  overflow: hidden;
}

.drive-view__main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  background-color: var(--color-bg-base);
}

.drive-search-bar {
  padding: var(--space-2) var(--space-5);
  border-bottom: 1px solid var(--color-border-lighter);
  background-color: var(--color-bg-surface);
}

.drive-view__content {
  flex: 1;
  overflow-y: auto;
  padding: var(--space-4) var(--space-5) var(--space-6);
}

.drive-view__foot {
  flex-shrink: 0;
  height: 40px;
  display: flex;
  align-items: center;
  padding: 0 var(--space-5);
  background-color: var(--color-bg-surface);
  border-top: 1px solid var(--color-border-lighter);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.drive-view__skeleton {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.drive-view__skeleton-row {
  display: block;
  height: 12px;
  border-radius: var(--radius-sm);
  background-color: var(--color-bg-subtle);
  animation: drive-view-shimmer 1.2s linear infinite;
}

@keyframes drive-view-shimmer {
  0% { opacity: 1; }
  50% { opacity: 0.55; }
  100% { opacity: 1; }
}

.drive-view__error {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-8) var(--space-4);
  text-align: center;
}

.drive-view__error-text {
  font-size: var(--font-size-body);
  color: var(--color-danger);
}

@media (max-width: 767px) {
  .drive-view__body {
    position: relative;
  }

  .drive-view__tree,
  .drive-view__main {
    width: 100%;
    flex: 1 1 auto;
  }

  .drive-view__tree {
    border-right: none;
  }

  .drive-search-bar {
    padding: var(--space-2) var(--space-4);
  }

  .drive-view__content {
    padding: var(--space-3) var(--space-4) var(--space-5);
  }

  .drive-view__foot {
    display: none;
  }
}
</style>
