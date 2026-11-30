<script setup lang="ts">
import { computed, ref } from 'vue'
import { getAdminChildren } from '@/api/driveAdmin'
import { DRIVE_ROOT_ID } from '@/utils/driveConstants'
import type { DriveNodeAdmin } from '@/types/drive'
import type { CoverWarning } from '@/types/enums'

/**
 * 封面选择器 —— 网盘节点 / 外部地址 / 清除
 *
 * ⚠️ **不自己上传** —— 只负责选；上传由页面调阶段二的网盘接口。
 *
 * ⚠️ **组件不直接调 api 的例外**：这里读网盘树是**浏览**行为，
 *    不是保存行为 —— 选中的结果仍然通过 props / emits 交给页面。
 *    页面不感知「怎么选的」，只拿到 nodeId。
 */

/** 封面异常的提示文案 */
const WARNING_TEXT: Record<string, string> = {
  node_missing: '封面引用的网盘节点已不存在',
  node_private: '封面所在的网盘目录对访客不可见',
  file_missing: '封面文件在数据库里但磁盘上已丢失',
}

const props = withDefaults(
  defineProps<{
    /** 封面引用的网盘节点 id */
    nodeId: number | null
    /** 外部封面地址 */
    url: string | null
    /** 封面异常提示 */
    warning?: CoverWarning
  }>(),
  {
    warning: null,
  },
)

const emit = defineEmits<{
  'update:nodeId': [value: number | null]
  'update:url': [value: string | null]
}>()

/** 选择器是否展开 */
const open = ref(false)
/** 当前浏览的目录 id */
const currentDirId = ref<number>(DRIVE_ROOT_ID)
/** 目录内容 */
const nodes = ref<DriveNodeAdmin[]>([])
/** 加载中 */
const loading = ref(false)
/** 外部地址输入 */
const externalUrl = ref(props.url ?? '')

/** 异常提示文案 */
const warningText = computed(() => {
  if (props.warning === null) return null
  return WARNING_TEXT[props.warning] ?? '封面不可用'
})

/** 打开选择器 */
async function toggle(): Promise<void> {
  open.value = !open.value
  if (open.value && nodes.value.length === 0) {
    await loadDir(currentDirId.value)
  }
}

/** 加载目录内容 */
async function loadDir(dirId: number): Promise<void> {
  loading.value = true
  try {
    const res = await getAdminChildren(dirId)
    nodes.value = res.items
  } catch {
    nodes.value = []
  } finally {
    loading.value = false
  }
}

/** 进入子目录 */
function enterDir(node: DriveNodeAdmin): void {
  currentDirId.value = node.id
  void loadDir(node.id)
}

/** 选一个文件作为封面 */
function select(node: DriveNodeAdmin): void {
  // ⚠️ **选了网盘节点就清掉外部地址** —— 两者互斥（coverNodeId 优先）
  emit('update:nodeId', node.id)
  emit('update:url', null)
  open.value = false
}

/** 用外部地址 */
function applyExternalUrl(): void {
  const value = externalUrl.value.trim()
  emit('update:url', value === '' ? null : value)
  // ⚠️ 外部地址优先时清掉节点引用
  emit('update:nodeId', null)
  open.value = false
}

/** 清除封面 */
function clear(): void {
  emit('update:nodeId', null)
  emit('update:url', null)
  externalUrl.value = ''
}
</script>

<template>
  <div class="cover-picker">
    <!-- 当前封面状态 -->
    <div class="cover-picker__current">
      <span v-if="nodeId !== null" class="cover-picker__value">网盘节点 #{{ nodeId }}</span>
      <span v-else-if="url !== null" class="cover-picker__value">外部地址：{{ url }}</span>
      <span v-else class="cover-picker__value cover-picker__value--empty">未设置封面</span>

      <el-button link type="primary" size="small" @click="toggle">
        {{ open ? '收起' : '选择' }}
      </el-button>
      <el-button
        v-if="nodeId !== null || url !== null"
        link
        type="danger"
        size="small"
        @click="clear"
      >
        清除
      </el-button>
    </div>

    <!-- ⚠️ **封面异常提示** —— 后端算出来的，前端只显示 -->
    <el-alert
      v-if="warningText !== null"
      type="warning"
      :closable="false"
      show-icon
      :title="warningText"
    />

    <!-- 选择面板 -->
    <div v-if="open" class="cover-picker__panel">
      <div class="cover-picker__panel-head">
        <el-button link type="primary" size="small" :disabled="currentDirId === DRIVE_ROOT_ID" @click="loadDir(DRIVE_ROOT_ID)">
          根目录
        </el-button>
      </div>

      <div v-loading="loading" class="cover-picker__nodes">
        <p v-if="nodes.length === 0 && !loading" class="cover-picker__empty">这个目录是空的</p>
        <button
          v-for="node in nodes"
          :key="node.id"
          type="button"
          class="cover-picker__node"
          @click="node.kind === 'dir' ? enterDir(node) : select(node)"
        >
          <el-icon><component :is="node.kind === 'dir' ? 'Folder' : 'Picture'" /></el-icon>
          <span class="cover-picker__node-name">{{ node.name }}</span>
        </button>
      </div>

      <!-- 外部地址逃生舱 -->
      <div class="cover-picker__external">
        <el-input
          v-model="externalUrl"
          size="small"
          placeholder="或填写外部图片地址（https://…）"
        />
        <el-button size="small" @click="applyExternalUrl">使用</el-button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.cover-picker {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  width: 100%;
}

.cover-picker__current {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.cover-picker__value {
  font-size: var(--font-size-caption);
  color: var(--color-text-regular);
  overflow-wrap: anywhere;
}

.cover-picker__value--empty {
  color: var(--color-text-placeholder);
}

.cover-picker__panel {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-3);
  border: 1px solid var(--color-border-lighter);
  border-radius: var(--radius-sm);
  background-color: var(--color-bg-surface);
}

.cover-picker__nodes {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  max-height: 200px;
  overflow-y: auto;
}

.cover-picker__node {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-2);
  border: none;
  border-radius: var(--radius-sm);
  background: none;
  color: var(--color-text-regular);
  font-size: var(--font-size-caption);
  text-align: left;
  cursor: pointer;
}

.cover-picker__node:hover {
  background-color: var(--color-bg-subtle);
}

.cover-picker__node:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

.cover-picker__node-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.cover-picker__empty {
  margin: 0;
  padding: var(--space-3);
  font-size: var(--font-size-micro);
  color: var(--color-text-placeholder);
  text-align: center;
}

.cover-picker__external {
  display: flex;
  gap: var(--space-2);
  align-items: center;
}
</style>
