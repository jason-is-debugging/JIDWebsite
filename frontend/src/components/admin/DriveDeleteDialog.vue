<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useDialogWidth } from '@/composables/useDialogWidth'
import { formatBytes, type DeleteStats } from '@/utils/driveTree'
import type { DriveNodeAdmin } from '@/types/drive'

/**
 * 后台删除确认对话框
 *
 * ⚠️ **必须有勾选项**（UI 要求），不勾选时确认按钮 disabled。
 *    但**后端不接收 `confirmed` 字段**（产品决策 B-30）——
 *    这是纯前端行为，不需要后端配合。
 *
 * ⚠️ **统计口径**：文件数精确，体积只是「已加载部分的体积」
 *    （树节点没有 size 字段）。统计不完整时必须明说，不能给管理员错觉。
 */

const props = defineProps<{
  /** 对话框开关 */
  modelValue: boolean
  /** 待删除的节点 */
  node: DriveNodeAdmin | null
  /** 递归统计结果 */
  stats: DeleteStats | null
  /** 正在加载子树以统计 */
  counting?: boolean
  /** 删除中 */
  deleting?: boolean
}>()

const emit = defineEmits<{
  'update:modelValue': [boolean]
  /** 确认删除 */
  confirm: []
}>()

/** 「我已知晓此操作不可撤销」勾选态 */
const acknowledged = ref(false)

/** 对话框每次打开都要重置勾选 —— 关闭后状态要重置 */
watch(
  () => props.modelValue,
  (open) => {
    if (open) acknowledged.value = false
  },
)

/** 统计是否覆盖了完整子树 */
const incomplete = computed(() => props.stats?.complete === false)

/** 统计摘要 */
const summary = computed(() => {
  const stats = props.stats
  if (!stats) return ''
  const parts = [`${stats.fileCount} 个文件`, `${stats.dirCount} 个目录`]
  if (stats.totalBytes > 0) parts.push(formatBytes(stats.totalBytes))
  return parts.join(' · ')
})

/** 弹窗宽度 —— 移动端全屏（UI §6.2） */
const dialogWidth = useDialogWidth('480px')
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    title="删除确认"
    :width="dialogWidth"
    append-to-body
    :close-on-click-modal="!deleting"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <div v-if="node" class="drive-delete">
      <p class="drive-delete__lead">⚠ 即将删除</p>

      <div class="drive-delete__target">
        <span class="drive-delete__name">{{ node.name }}</span>
        <span class="drive-delete__path">/{{ node.path }}</span>
      </div>

      <!-- 统计区 -->
      <div v-if="counting" class="drive-delete__counting">
        正在统计…
      </div>

      <div v-else-if="stats" class="drive-delete__stats" :class="{ 'drive-delete__stats--dim': incomplete }">
        <p class="drive-delete__stats-label">将删除：</p>
        <p class="drive-delete__stats-value">{{ summary }}</p>
      </div>

      <!-- 单文件：显示大小 -->
      <p v-if="node && node.kind === 'file'" class="drive-delete__size">
        大小：{{ formatBytes(node.size) }}
      </p>

      <!-- 统计不完整 -->
      <p v-if="incomplete" class="drive-delete__incomplete">
        ⚠ 部分内容未能统计，实际删除数量可能更多。
      </p>

      <!-- 无回收站警告 -->
      <div class="drive-delete__warning">
        站点没有回收站。删除后无法恢复。
      </div>

      <!-- 强制勾选 -->
      <el-checkbox v-model="acknowledged" class="drive-delete__ack">
        我已知晓此操作不可撤销
      </el-checkbox>
    </div>

    <template #footer>
      <div class="drive-delete__footer">
        <el-button :disabled="deleting" @click="emit('update:modelValue', false)">取消</el-button>
        <el-button
          type="danger"
          :disabled="!acknowledged || counting || deleting"
          :loading="deleting"
          @click="emit('confirm')"
        >
          确认删除
        </el-button>
      </div>
    </template>
  </el-dialog>
</template>

<style scoped>
.drive-delete__lead {
  font-size: var(--font-size-body-lg);
  font-weight: 600;
  color: var(--color-danger);
}

.drive-delete__target {
  margin-top: var(--space-3);
  padding: var(--space-3);
  border: 1px solid var(--color-border-lighter);
  border-radius: var(--radius-md);
}

.drive-delete__name {
  display: block;
  font-size: var(--font-size-body-lg);
  font-weight: 500;
  color: var(--color-text-primary);
}

.drive-delete__path {
  display: block;
  margin-top: var(--space-1);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
  overflow-wrap: anywhere;
}

.drive-delete__counting {
  margin-top: var(--space-3);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.drive-delete__stats {
  margin-top: var(--space-3);
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-subtle);
}

/* 统计不完整 → 整块标灰 */
.drive-delete__stats--dim {
  opacity: 0.7;
}

.drive-delete__stats-label {
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

/* 数字用主文字色加粗 —— 让数字可扫读 */
.drive-delete__stats-value {
  margin-top: var(--space-1);
  font-size: var(--font-size-body-lg);
  font-weight: 600;
  color: var(--color-text-primary);
  font-variant-numeric: tabular-nums;
}

.drive-delete__size {
  margin-top: var(--space-2);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
  font-variant-numeric: tabular-nums;
}

.drive-delete__incomplete {
  margin-top: var(--space-2);
  font-size: var(--font-size-caption);
  color: var(--color-warning);
}

.drive-delete__warning {
  margin-top: var(--space-3);
  padding: var(--space-3);
  border-left: 3px solid var(--color-warning);
  border-radius: var(--radius-sm);
  background-color: var(--color-warning-light-9);
  font-size: var(--font-size-caption);
  color: var(--color-text-primary);
}

.drive-delete__ack {
  margin-top: var(--space-4);
}

/* 底部操作区 —— 移动端按钮通栏（UI §6.2：确认按钮在底部吸底） */
.drive-delete__footer {
  display: flex;
  gap: var(--space-2);
}

@media (max-width: 767px) {
  /* 移动端：确认按钮占满整行，避免窄屏下点不中 */
  .drive-delete__footer {
    flex-direction: column;
  }

  .drive-delete__footer :deep(.el-button) {
    width: 100%;
    margin-left: 0;
  }
}
</style>
