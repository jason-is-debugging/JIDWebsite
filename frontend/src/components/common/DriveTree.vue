<script setup lang="ts">
import { computed, ref } from 'vue'
import FileIcon from '@/components/common/FileIcon.vue'
import type { DriveTreeNode, DriveTreeResponse } from '@/types/drive'
import { DRIVE_ROOT_ID as ROOT_ID } from '@/utils/driveConstants'

/**
 * 网盘目录树 —— 访客 / 后台同构
 *
 * ⚠️ **唯一发请求的组件**（el-tree 的 lazy 模式要求 load 回调在组件内部）。
 *    其余组件都不发请求，数据由页面层下传。
 */

const props = withDefaults(
  defineProps<{
    /** 访客 / 后台 —— 决定点击语义与节点渲染 */
    mode: 'visitor' | 'admin'
    /** 树接口。传函数而非固定 api —— 两个端的接口路径与鉴权要求不同 */
    treeApi: (parentId: number) => Promise<DriveTreeResponse>
    /** 当前选中的节点 ID */
    currentId?: number | null
    /** 树栏标题 */
    title?: string
    /** 树栏副标题 */
    subtitle?: string
    /** 后台开启节点拖拽移动（N-09）；访客端禁用 */
    draggable?: boolean
  }>(),
  {
    currentId: null,
    title: '网盘',
    subtitle: '公开文件区',
    draggable: false,
  },
)

const emit = defineEmits<{
  /**
   * 节点点击
   *
   * ⚠️ 带 `kind` —— 访客点文件要跳父目录、后台点文件要选中，
   *    两种行为不同（UI 决策 D22），由页面层按 kind 分流。
   */
  'node-click': [node: DriveTreeNode]
  /** 拖拽移动：把 sourceId 移到 targetParentId */
  move: [sourceId: number, targetParentId: number]
}>()

/** 根节点 ID —— 契约 §2.2 固定为 1 */

/**
 * 已加载节点表：id → 原始 DriveTreeNode
 *
 * ⚠️ **不依赖 Element Plus 的 node 对象读 kind**（它只有 label / children / leaf 等框架字段）。
 *    用 Map 查表拿到原始节点，kind 100% 可靠。
 *    也**绝不用 node.leaf 反推类型** —— 空目录也是 leaf（决策 D21）。
 */
const nodeMap = ref<Map<number, DriveTreeNode>>(new Map())

/** 加载失败的节点 ID —— 显示重试图标 */
const failedIds = ref<Set<number>>(new Set())

/**
 * 已加载目录 → 其**真实**的 `has_children`（不考虑权限）
 *
 * ⚠️ 判据是「**已经加载过**」——
 *    没加载过的目录此刻正在转圈，谈不上空不空。
 *
 * ⚠️ 存的是**真实口径**（`res.node.hasChildren`），不是子节点数。
 *    「子节点全私有」与「真的空」在**可见口径**下都是 0，
 *    只有真实口径能把两者分开。
 */
const loadedRealHasChildren = ref<Map<number, boolean>>(new Map())

/**
 * 已加载目录 → 访客**可见**的子节点数
 *
 * ⚠️ 与 [`loadedRealHasChildren`] 配对使用：
 *    真实有子节点 + 可见 0 个 → 剪枝空。
 */
const visibleChildCounts = ref<Map<number, number>>(new Map())

/**
 * el-tree 的 isLeaf 语义是「**是**叶子节点」，
 * 契约的 has_children 语义是「**有**子节点」—— 两者方向相反。
 *
 * Element Plus 在懒加载模式下把用户给的 isLeaf **直接赋值**给节点状态
 * （源码 node.mjs 的 updateLeafState：`this.isLeaf = this.isLeafByUser`），不做转换。
 *
 * ⚠️ 写成 `isLeaf: 'hasChildren'` 会让**所有目录都被当成叶子、永远展不开**。
 *    该行为已被 `__tests__/isleaf-mapping.spec.ts` 锁定。
 */
function isLeafByHasChildren(data: { hasChildren?: boolean }): boolean {
  return data.hasChildren !== true
}

/**
 * 访客侧：没有可见子节点的**目录**仍然可展开
 *
 * ## 为什么
 *
 * 访客树接口的 `items[].has_children` 是**可见口径** —— 子节点全私有的目录
 * 拿到的是 `false`，于是 el-tree 把它当叶子，**不画展开箭头**。
 *
 * ⚠️ **后果是「剪枝空」这件事访客永远看不到** ——
 *    那个目录看起来跟"真的空目录"一模一样，没有任何提示。
 *
 * 而 UI 设计 §3.4 要求：展开后返回空数组时，
 * 在该节点下方显示灰色小字「此目录下没有可公开的内容」。
 *
 * **两种空态在访客视角下必须能区分开** ——
 * 「这个目录是空的」与「这个目录里有东西，但没对外开放」是两回事。
 *
 * ## 代价
 *
 * 真的空目录也会多一次请求（展开后 `node.has_children = false` → 不显示提示，
 * 展开箭头随即消失）。个人站的树规模小，这个代价可以接受。
 *
 * ⚠️ **文件节点永远不可展开** —— 文件没有"目录下的内容"，
 *    在文件下面挂「此目录下没有可公开的内容」语义完全不通（决策 D21）。
 */
function isLeafForVisitor(data: { kind?: string; hasChildren?: boolean }): boolean {
  if (data.kind === 'dir') return false
  return data.hasChildren !== true
}

/**
 * el-tree 的 props 映射
 *
 * ⚠️ **访客与后台的叶子判定不同** ——
 *    访客树的 `items[].hasChildren` 是**可见口径**（剪枝后），
 *    「子节点全私有」的目录拿到 `false`；若照搬后台口径，
 *    那个目录会被当成叶子，访客永远看不到「没有可公开的内容」的提示。
 *
 *    后台树不剪枝，两个口径一致 → 用同一个判定即可。
 */
const treeProps = computed(() => ({
  label: 'label',
  children: 'children',
  isLeaf: props.mode === 'visitor' ? isLeafForVisitor : isLeafByHasChildren,
}))

/**
 * 懒加载树的初始数据 —— **必须是稳定的同一个引用**
 *
 * ⚠️ **踩过的坑**：写成 `:data="[]"`（模板里的字面量）时，
 *    每次组件重渲染都会产生一个**新的空数组** → el-tree 内部的
 *    `watch(() => props.data)` 触发 → `store.setData([])` →
 *    `root.setData([])` 里有一句 `this.childNodes = []`，
 *    **把刚加载出来的懒加载子节点全部清掉**。
 *
 *    表现：接口明明返回了子目录，树却永远显示「No Data」。
 *
 * ⚠️ 触发重渲染的元凶就是本组件自己 —— `nodeMap` / `failedIds` /
 *    `loadedRealHasChildren` / `visibleChildCounts` 都是 ref，每次加载都换新引用。
 *    所以这里必须用**模块级常量**，不能用组件内的 ref（ref 也会换引用）。
 */
const EMPTY_TREE_DATA: Record<string, unknown>[] = []

/**
 * 契约节点 → el-tree 懒加载模式的数据项
 *
 * ⚠️ **空数组必须真的传 []**，不能传 undefined ——
 *    el-tree 把 `children === undefined` 视为「还没加载」，会一直转圈。
 *
 * ⚠️ **必须带上 `kind`** —— 插槽里要靠它区分目录与文件，
 *    叶子判定（`isLeaf`）也要靠它 —— 空目录的 hasChildren 是 false，
 *    用它判断会把空目录显示成文件图标（决策 D21）。
 *
 * ⚠️ **这里的 `hasChildren` 是可见口径**（访客侧已剪枝）——
 *    只作为「可见子节点」的辅助信息，不参与空态判定。
 */
function toTreeItems(items: DriveTreeNode[]): Record<string, unknown>[] {
  return items.map((item) => ({
    id: item.id,
    label: item.name,
    kind: item.kind,
    hasChildren: item.hasChildren,
  }))
}

/**
 * 懒加载回调
 *
 * ⚠️ **resolve 必须被无条件调用** —— 成功、失败、**空数组**三种情况都要调，
 *    否则那个节点会永远转圈。
 *
 * ⚠️ **`res.node` 就是被展开的那个节点**（`load` 按节点触发）——
 *    它的 `hasChildren` 是**真实口径**（这个目录实际有没有子节点），
 *    正好用来区分「真的空」与「子节点全私有」。
 */
async function handleLoad(node: unknown, resolve: (data: unknown[]) => void): Promise<void> {
  // 根节点的 level 为 0，它请求的是根目录的内容
  const level = (node as { level?: number } | null)?.level ?? 0
  const parentId = level === 0 ? ROOT_ID : ((node as { key?: number }).key ?? ROOT_ID)

  try {
    const res = await props.treeApi(parentId)
    const next = new Map(nodeMap.value)
    for (const item of res.items) next.set(item.id, item)
    nodeMap.value = next

    const failed = new Set(failedIds.value)
    failed.delete(parentId)
    failedIds.value = failed

    // 记录「这个目录已加载过」+ 它的**真实** has_children。
    // ⚠️ 后台树不剪枝，两个口径一致 —— 这里记真实口径对后台同样正确。
    const flags = new Map(loadedRealHasChildren.value)
    flags.set(parentId, res.node.hasChildren)
    loadedRealHasChildren.value = flags

    // 同时记下访客**可见**的子节点数 —— 与真实口径配对判定剪枝空
    const counts = new Map(visibleChildCounts.value)
    counts.set(parentId, res.items.length)
    visibleChildCounts.value = counts

    // ✅ 必须调用 resolve，且传数组（哪怕空）
    resolve(toTreeItems(res.items))
  } catch {
    // ⚠️ 失败也要 resolve，否则 loading 永远转圈
    resolve([])
    const failed = new Set(failedIds.value)
    failed.add(parentId)
    failedIds.value = failed
  }
}

/** 节点点击 —— 查表拿原始节点，kind 一定有 */
function handleNodeClick(node: unknown): void {
  const id = (node as { key?: number }).key
  if (typeof id !== 'number') return
  const item = nodeMap.value.get(id)
  if (!item) return
  emit('node-click', item)
}

/**
 * 某节点展开后是否是「剪枝后为空的目录」
 *
 * ⚠️ **必须先判断 kind === 'dir'** —— 文件节点永远不显示
 *    「此目录下没有可公开的内容」（决策 D21）。
 *
 * ## 判据：真实口径 `has_children` + 可见口径加载到了 0 个
 *
 * | 目录实际情况 | 真实 `has_children` | 可见子节点数 | 该显示提示吗 |
 * | --- | --- | --- | --- |
 * | 真的没有子节点 | `false` | 0 | ❌ 不显示 —— 该说「这个目录是空的」 |
 * | 子节点**全是私有的** | `true` | 0 | ✅ 显示「此目录下没有可公开的内容」 |
 * | 有公开子节点 | `true` | > 0 | ❌ 不显示 |
 *
 * ⚠️ **只看「加载到的子节点数为 0」是不够的** —— 那分不清
 *    「真的空」与「子节点全私有」。真实口径才能分开。
 *
 * ⚠️ **必须先判断「已经加载过」** —— 没加载过的目录此刻正在转圈，
 *    谈不上空不空。
 *
 * ⚠️ **后台树不剪枝** —— 真实口径与可见口径一致，
 *    「真实有子节点」必然「加载到了 > 0 个」，所以后台永远不显示这句。
 *
 * ⚠️ **读 `nodeMap` 的 kind，不读 `loadedRealHasChildren` 的值来判类型** ——
 *    `nodeMap` 装的是**原始契约节点**，`kind` 100% 可靠（决策 D21）。
 */
function isPrunedEmptyDir(nodeId: number): boolean {
  const node = nodeMap.value.get(nodeId)
  if (!node || node.kind !== 'dir') return false
  // 没加载过 → 还在转圈，不是空
  const realHasChildren = loadedRealHasChildren.value.get(nodeId)
  if (realHasChildren === undefined) return false
  // 真的没有子节点 → 「这个目录是空的」，不该显示「没有可公开的内容」
  if (!realHasChildren) return false
  // 真实有子节点，但访客一个都看不到 → 剪枝空
  return visibleChildCounts.value.get(nodeId) === 0
}

/** 树是否为空（根下没有任何可见子节点） */
const isEmpty = computed(() => nodeMap.value.size === 0)

/** 根节点是否加载失败 */
const rootFailed = computed(() => failedIds.value.has(ROOT_ID))

/** 只有目录可以当拖拽落点；文件不能作为父节点 */
function allowDrop(_draggingNode: unknown, targetNode: unknown, type: 'prev' | 'inner' | 'next'): boolean {
  if (type !== 'inner') return false
  const targetId = (targetNode as { key?: number } | null)?.key
  return typeof targetId === 'number' && nodeMap.value.get(targetId)?.kind === 'dir'
}

function handleNodeDrop(draggingNode: unknown, targetNode: unknown): void {
  const sourceId = (draggingNode as { key?: number } | null)?.key
  const targetId = (targetNode as { key?: number } | null)?.key
  if (typeof sourceId !== 'number' || typeof targetId !== 'number') return
  emit('move', sourceId, targetId)
}
</script>

<template>
  <div class="drive-tree">
    <!-- 树栏标题 -->
    <header class="drive-tree__head">
      <h2 class="drive-tree__title">{{ props.title }}</h2>
      <p class="drive-tree__subtitle">{{ props.subtitle }}</p>
    </header>

    <!-- 树体 -->
    <div class="drive-tree__body">
      <!-- 加载失败 -->
      <div v-if="rootFailed" class="drive-tree__state">
        <p class="drive-tree__state-text">目录加载失败</p>
        <p class="drive-tree__state-hint">服务暂时无法访问，请稍后再试。</p>
      </div>

      <!-- 树 -->
      <el-tree
        v-else
        class="drive-tree__el"
        node-key="id"
        lazy
        :load="handleLoad"
        :props="treeProps"
        :data="EMPTY_TREE_DATA"
        :draggable="props.draggable"
        :allow-drop="allowDrop"
        :expand-on-click-node="false"
        :highlight-current="false"
        @node-click="handleNodeClick"
        @node-drop="handleNodeDrop"
      >
        <template #default="{ data }">
          <span class="drive-tree__node">
            <!--
              ⚠️ 图标按 `kind` 判定，**不能用 hasChildren** ——
                 空目录的 hasChildren 是 false，用它判断会把空目录显示成文件图标。
            -->
            <FileIcon :kind="data.kind" :name="data.label" class="drive-tree__node-icon" />
            <span class="drive-tree__node-label" :title="data.label">{{ data.label }}</span>
            <!-- 剪枝后为空的目录提示 -->
            <span v-if="isPrunedEmptyDir(data.id)" class="drive-tree__pruned">
              此目录下没有可公开的内容
            </span>
          </span>
        </template>
      </el-tree>

      <!-- 空态 -->
      <p v-if="isEmpty" class="drive-tree__empty">网盘里还没有内容</p>
    </div>
  </div>
</template>

<style scoped>
.drive-tree {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  background-color: var(--color-bg-surface);
}

.drive-tree__head {
  flex-shrink: 0;
  padding: var(--space-4) var(--space-4) var(--space-3);
  border-bottom: 1px solid var(--color-border-lighter);
}

.drive-tree__title {
  font-size: var(--font-size-h3);
  font-weight: 600;
  line-height: var(--line-height-h3);
  color: var(--color-text-primary);
}

.drive-tree__subtitle {
  margin-top: var(--space-1);
  font-size: var(--font-size-caption);
  line-height: var(--line-height-caption);
  color: var(--color-text-secondary);
}

.drive-tree__body {
  flex: 1;
  overflow-y: auto;
  padding: var(--space-3) var(--space-2);
}

.drive-tree__state {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-6) var(--space-3);
  text-align: center;
}

.drive-tree__state-text {
  font-size: var(--font-size-body);
  font-weight: 500;
  color: var(--color-danger);
}

.drive-tree__state-hint {
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.drive-tree__empty {
  padding: var(--space-6) var(--space-3);
  text-align: center;
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.drive-tree__node {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.drive-tree__node-icon {
  flex-shrink: 0;
}

.drive-tree__node-label {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 剪枝提示：12px 灰字，只在展开后的目录下方出现 */
.drive-tree__pruned {
  flex-shrink: 0;
  font-size: var(--font-size-micro);
  color: var(--color-text-placeholder);
}

/* 目录行高 32px，与 UI 设计 §3.4 一致 */
:deep(.el-tree-node__content) {
  height: 32px;
  border-radius: var(--radius-md);
}
</style>
