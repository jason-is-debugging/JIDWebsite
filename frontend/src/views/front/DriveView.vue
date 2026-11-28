<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import DriveTree from '@/components/common/DriveTree.vue'
import DriveBreadcrumb from '@/components/common/DriveBreadcrumb.vue'
import DriveFileTable from '@/components/common/DriveFileTable.vue'
import DriveNotFoundPanel from '@/components/front/DriveNotFoundPanel.vue'
import { getPublicChildren, getPublicNode, getPublicTree } from '@/api/drive'
import { ApiCode, ApiError } from '@/types/common'
import { normalizeCode } from '@/utils/error'
import { useMediaQuery } from '@/composables/useMediaQuery'
import type { DriveAncestor, DriveTreeNode, PublicDriveNode } from '@/types/drive'
import { DRIVE_ROOT_ID as ROOT_ID } from '@/utils/driveConstants'

/**
 * 访客网盘页
 *
 * 编排：目录树 + 面包屑 + 内容表。持有当前目录状态。
 *
 * ⚠️ **访客端不出现任何权限 UI**（UI 决策 D4）——
 *    响应里没有 permission 字段，显示灰色不可点节点等于泄露私有目录的存在。
 */

/** 根节点 ID —— 契约 §2.2 固定为 1 */

const route = useRoute()
const router = useRouter()

/** 移动端判定 —— <768px */
const isMobile = useMediaQuery('(max-width: 767px)')

/** 移动端 Tab：目录 / 文件列表 */
type MobileTab = 'tree' | 'list'
const mobileTab = ref<MobileTab>('list')

/** 当前目录 ID —— URL query 优先，刷新可还原 */
const currentDirId = computed(() => {
  const raw = route.query.dir
  const id = Number.parseInt(typeof raw === 'string' ? raw : '', 10)
  return Number.isInteger(id) && id > 0 ? id : ROOT_ID
})

/** 当前目录名 */
const currentName = ref('根目录')

/** 祖先链 —— 来自 GET /api/drive/nodes/{id} 的 ancestors */
const ancestors = ref<DriveAncestor[]>([])

/** 内容列表 */
const items = ref<PublicDriveNode[]>([])

/** 加载态 */
const loading = ref(false)

/** 错误态 */
const errorMessage = ref<string | null>(null)

/** 404 —— 节点不存在或对访客不可见 */
const notFound = ref(false)

/**
 * 请求序号 —— 丢弃过期响应
 *
 * 快速切换目录时两次请求可能后到先至，旧响应会让列表显示错乱。
 */
let requestSeq = 0

/** 加载当前目录的内容列表 */
async function loadChildren(dirId: number): Promise<void> {
  const seq = ++requestSeq
  loading.value = true
  errorMessage.value = null
  notFound.value = false

  try {
    const res = await getPublicChildren(dirId)
    // 过期响应直接丢弃
    if (seq !== requestSeq) return
    items.value = res.items
    currentName.value = res.node.name
    // ⚠️ `node.hasChildren` 是**真实**口径 —— 空态判定的唯一依据
    nodeHasChildren.value = res.node.hasChildren
  } catch (err) {
    if (seq !== requestSeq) return
    items.value = []
    nodeHasChildren.value = null
    if (err instanceof ApiError && normalizeCode(err.code) === ApiCode.RESOURCE_NOT_VISIBLE) {
      // 不可见与不存在都返回 30002 —— 统一按「找不到」处理，不区分
      notFound.value = true
    } else {
      errorMessage.value = err instanceof Error ? err.message : '文件列表加载失败'
    }
  } finally {
    if (seq === requestSeq) loading.value = false
  }
}

/**
 * 加载祖先链
 *
 * ⚠️ **不靠树缓存向上拼** —— 访客树是懒加载的，深链时没有完整的祖先链。
 */
async function loadAncestors(dirId: number): Promise<void> {
  try {
    const res = await getPublicNode(dirId)
    ancestors.value = res.ancestors
    currentName.value = res.node.name
  } catch {
    // 祖先链拿不到时退化为只有当前目录名（配合「上一级」补偿）
    ancestors.value = []
  }
}

/** 进入目录 */
function enterDirectory(dirId: number): void {
  void router.replace({ name: 'front-drive', query: { dir: String(dirId) } })
  // 移动端：选了目录后自动切到「文件列表」Tab
  if (isMobile.value) mobileTab.value = 'list'
}

/**
 * 树节点点击 —— UI 决策 D22
 *
 * 访客点目录 → 进入该目录
 * 访客点文件 → **跳到父目录**（树是导航控件，点文件没有「打开」语义）
 */
function handleTreeClick(node: DriveTreeNode): void {
  if (node.kind === 'dir') {
    enterDirectory(node.id)
  } else {
    enterDirectory(node.parentId ?? ROOT_ID)
  }
}

/** 内容表点击 —— 目录进入，文件不处理（下载走行内按钮） */
function handleEnter(node: PublicDriveNode): void {
  if (node.kind === 'dir') enterDirectory(node.id)
}

/** 面包屑跳级 */
function handleNavigate(id: number): void {
  enterDirectory(id)
}

/** 返回上一级 —— 没有历史深度时降级为回根目录 */
function goUp(): void {
  if (window.history.state?.back) {
    router.back()
  } else {
    enterDirectory(ROOT_ID)
  }
}

/**
 * 当前目录**实际**有没有子节点 —— **真实**口径
 *
 * ⚠️ 来自 `GET /drive/nodes/{id}/children` 响应的 `node.hasChildren`，
 *    与权限无关：目录里全是私有子节点时它是 `true`。
 *
 * ⚠️ **null = 还没加载到** —— 加载失败或还没返回时无法判定，
 *    按真空目录处理（宁可少说一句，也不给访客泄露「这里曾经有私有文件」）。
 */
const nodeHasChildren = ref<boolean | null>(null)

/**
 * 空态类型 —— UI 设计 §3.5 访客端三种空态
 *
 * | 场景 | 类型 | 文案 |
 * | --- | --- | --- |
 * | 根目录没有任何公开内容 | `root` | 「这里还没有公开文件」 |
 * | 某个目录**确实**没东西 | `dir` | 「这个目录是空的」 |
 * | 目录里**所有子节点都是私有的**（剪枝后为空） | `pruned` | 「此目录下没有可公开的内容」 |
 *
 * ⚠️ **判据是 `node.hasChildren`（真实口径）** —— 不能再用
 *    「树接口 items 长度 vs 内容列表 items 长度」对比：
 *    两个接口走**同一个**剪枝函数（`list_visible_children`），
 *    返回长度**恒等**，对比永远得 0，`pruned` 是死代码。
 *
 * ⚠️ 「这个目录是空的」等于告诉访客「这目录确实是空的」，
 *    而「没有可公开的内容」只暗示有内容、不说有几个、不说什么内容 ——
 *    措辞差异就是信息泄露差异。
 *
 * ⚠️ 根节点恒为 public，**不会**被剪枝 → 根目录只有 `root` / `dir` 两种。
 */
const emptyKind = computed<'root' | 'dir' | 'pruned'>(() => {
  if (items.value.length > 0) return 'dir'
  if (currentDirId.value === ROOT_ID) return 'root'
  // 列表为空 —— 看这个目录**实际**有没有子节点：
  // 有 → 子节点存在但全被剪掉了 → 「没有可公开的内容」
  if (nodeHasChildren.value === true) return 'pruned'
  return 'dir'
})

onMounted(async () => {
  await Promise.all([
    loadChildren(currentDirId.value),
    loadAncestors(currentDirId.value),
  ])
})

// URL 变化 → 重新加载（深链、面包屑跳级、浏览器前进后退都走这里）
watch(currentDirId, (id) => {
  // 换目录先把标记清掉 —— 否则会拿上一个目录的判定判空态
  nodeHasChildren.value = null
  void loadChildren(id)
  void loadAncestors(id)
})

/** 访客树接口 —— 直接传给树组件 */
const treeApi = (parentId: number) => getPublicTree(parentId)
</script>

<template>
  <div class="drive-view">
    <!-- 移动端 Tab 切换（决策 D17：不是上下堆叠） -->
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
      <!-- 左：目录树 -->
      <aside class="drive-view__tree" :class="{ 'drive-view__tree--mobile': isMobile }">
        <DriveTree
          mode="visitor"
          :tree-api="treeApi"
          title="网盘"
          subtitle="公开文件区"
          @node-click="handleTreeClick"
        />
      </aside>

      <!-- 右：内容区 -->
      <main class="drive-view__main" :class="{ 'drive-view__main--mobile': isMobile }">
        <!-- 面包屑 -->
        <DriveBreadcrumb
          :ancestors="ancestors"
          :current-name="currentName"
          @navigate="handleNavigate"
        />

        <!-- 内容 -->
        <div class="drive-view__content">
          <!-- 404：原地渲染，保留目录上下文 -->
          <DriveNotFoundPanel
            v-if="notFound"
            visible
            @home="enterDirectory(ROOT_ID)"
            @back="goUp"
          />

          <!-- 加载 / 错误 / 内容 -->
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
            @enter="handleEnter"
          />
        </div>

        <!-- 底部提示条 -->
        <footer class="drive-view__foot">网盘仅提供公开文件下载，不提供预览。</footer>
      </main>
    </div>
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

/* 加载骨架 */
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
  0% {
    opacity: 1;
  }
  50% {
    opacity: 0.55;
  }
  100% {
    opacity: 1;
  }
}

/* 错误态 */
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

/* 移动端：Tab 切换，两栏不并排 */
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

  .drive-view__content {
    padding: var(--space-3) var(--space-4) var(--space-5);
  }

  .drive-view__foot {
    display: none;
  }
}
</style>