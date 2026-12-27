<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useDialogWidth } from '@/composables/useDialogWidth'
import { formatBytes, type DeleteStats } from '@/utils/driveTree'
import type { DriveNodeAdmin } from '@/types/drive'
import type { MediaReference } from '@/types/phaseFour'

/**
 * 后台删除确认对话框 —— 媒体引用保护（R-05）
 *
 * ⚠️ 文件被文章 / 站点配置引用时默认禁用删除，列出引用标题让管理员先处理。
 *    只有显式勾选「强行删除（可能导致裂图）」才允许提交。
 * ⚠️ 统计文案写清文件数、目录数、体积，危险操作必须二次确认。
 */

const props = defineProps<{
  modelValue: boolean
  node: DriveNodeAdmin | null
  stats: DeleteStats | null
  counting?: boolean
  deleting?: boolean
  /** 媒体引用信息；加载中为 null */
  references: MediaReference[] | null
  referencesLoading?: boolean
}>()

const emit = defineEmits<{
  'update:modelValue': [boolean]
  confirm: [force: boolean]
}>()

const acknowledged = ref(false)
const forceDelete = ref(false)

watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      acknowledged.value = false
      forceDelete.value = false
    }
  },
)

const incomplete = computed(() => props.stats?.complete === false)
const hasReferences = computed(() => (props.references?.length ?? 0) > 0)
const canConfirm = computed(
  () =>
    acknowledged.value &&
    !props.counting &&
    !props.deleting &&
    !props.referencesLoading &&
    (!hasReferences.value || forceDelete.value),
)

const summary = computed(() => {
  const stats = props.stats
  if (!stats) return ''
  const parts = [`${stats.fileCount} 个文件`, `${stats.dirCount} 个目录`]
  if (stats.totalBytes > 0) parts.push(formatBytes(stats.totalBytes))
  return parts.join(' · ')
})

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

      <div v-if="counting" class="drive-delete__counting">正在统计…</div>
      <div v-else-if="stats" class="drive-delete__stats" :class="{ 'drive-delete__stats--dim': incomplete }">
        <p class="drive-delete__stats-label">将删除：</p>
        <p class="drive-delete__stats-value">{{ summary }}</p>
      </div>

      <p v-if="node.kind === 'file'" class="drive-delete__size">
        大小：{{ formatBytes(node.size) }}
      </p>

      <p v-if="incomplete" class="drive-delete__incomplete">
        ⚠ 部分内容未能统计，实际删除数量可能更多。
      </p>

      <!-- 媒体引用保护 —— 默认不删 -->
      <div v-if="referencesLoading" class="drive-delete__refs">正在检查引用…</div>
      <div v-else-if="hasReferences" class="drive-delete__refs drive-delete__refs--warn">
        <p class="drive-delete__refs-title">
          ⚠ 该资源被 {{ references?.length }} 处引用，默认不允许删除：
        </p>
        <ul class="drive-delete__refs-list">
          <li v-for="ref in references" :key="`${ref.refType}-${ref.refId}`">
            {{ ref.title }}
          </li>
        </ul>
        <el-checkbox v-model="forceDelete" class="drive-delete__ack">
          我已知晓强行删除会导致文章裂图，仍要删除
        </el-checkbox>
      </div>

      <div class="drive-delete__warning">站点没有回收站。删除后无法恢复。</div>

      <el-checkbox v-model="acknowledged" class="drive-delete__ack">
        我已知晓此操作不可撤销
      </el-checkbox>
    </div>

    <template #footer>
      <div class="drive-delete__footer">
        <el-button :disabled="deleting" @click="emit('update:modelValue', false)">取消</el-button>
        <el-button
          type="danger"
          :disabled="!canConfirm"
          :loading="deleting"
          @click="emit('confirm', forceDelete)"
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

.drive-delete__stats--dim {
  opacity: 0.7;
}

.drive-delete__stats-label {
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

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
  color: var(--color-private-on-light);
}

.drive-delete__refs {
  margin-top: var(--space-3);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.drive-delete__refs--warn {
  padding: var(--space-3);
  border-left: 3px solid var(--color-warning);
  border-radius: var(--radius-sm);
  background-color: var(--color-warning-light-9);
  color: var(--color-text-primary);
}

.drive-delete__refs-title {
  margin: 0;
  font-weight: 600;
  color: var(--color-private-on-light);
}

.drive-delete__refs-list {
  margin: var(--space-2) 0;
  padding-left: var(--space-5);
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

.drive-delete__footer {
  display: flex;
  gap: var(--space-2);
}

@media (max-width: 767px) {
  .drive-delete__footer {
    flex-direction: column;
  }

  .drive-delete__footer :deep(.el-button) {
    width: 100%;
    margin-left: 0;
  }
}
</style>
