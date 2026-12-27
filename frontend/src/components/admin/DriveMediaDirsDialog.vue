<script setup lang="ts">
import { ref, watch } from 'vue'
import { ElMessage } from 'element-plus'
import { useDialogWidth } from '@/composables/useDialogWidth'
import { ensureMediaDirs } from '@/api/phaseFour'

/**
 * 一键建媒体目录（N-11）
 *
 * ⚠️ 后端一次调用幂等确保 `media/images|videos|attachments` 全部存在。
 */

const props = defineProps<{ modelValue: boolean }>()

const emit = defineEmits<{
  'update:modelValue': [boolean]
  done: []
}>()

const dialogWidth = useDialogWidth('420px')

const submitting = ref(false)
const error = ref<string | null>(null)
const summary = ref<string | null>(null)

const MEDIA_DIRS = ['/media', '/media/images', '/media/videos', '/media/attachments'] as const

watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      error.value = null
      summary.value = null
    }
  },
)

async function handleCreate(): Promise<void> {
  submitting.value = true
  error.value = null
  try {
    const res = await ensureMediaDirs()
    const createdPaths = res.created.map((id) => `#${id}`).join('、')
    summary.value =
      res.created.length > 0
        ? `已创建 ${res.created.length} 个目录${createdPaths ? `（${createdPaths}）` : ''}`
        : '媒体目录均已存在'
    ElMessage.success(summary.value)
    emit('done')
    emit('update:modelValue', false)
  } catch {
    error.value = '创建失败，请稍后重试'
  } finally {
    submitting.value = false
  }
}
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    title="一键创建媒体目录"
    :width="dialogWidth"
    :close-on-click-modal="!submitting"
    append-to-body
    @update:model-value="emit('update:modelValue', $event)"
  >
    <p class="drive-media__lead">将在网盘根目录创建以下结构（已存在的目录会自动跳过）：</p>
    <ul class="drive-media__list">
      <li v-for="dir in MEDIA_DIRS" :key="dir">{{ dir }}</li>
    </ul>
    <p v-if="summary" class="drive-media__hint">{{ summary }}</p>
    <p v-if="error" class="drive-media__error">{{ error }}</p>

    <template #footer>
      <div class="drive-media__footer">
        <el-button :disabled="submitting" @click="emit('update:modelValue', false)">取消</el-button>
        <el-button type="primary" :loading="submitting" @click="handleCreate">立即创建</el-button>
      </div>
    </template>
  </el-dialog>
</template>

<style scoped>
.drive-media__lead {
  font-size: var(--font-size-body);
  color: var(--color-text-regular);
}

.drive-media__list {
  padding: var(--space-3);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-subtle);
  font-family: var(--font-mono);
  font-size: var(--font-size-caption);
  color: var(--color-text-primary);
}

.drive-media__error,
.drive-media__hint {
  font-size: var(--font-size-caption);
  color: var(--color-danger);
}

.drive-media__hint {
  color: var(--color-text-secondary);
}

.drive-media__footer {
  display: flex;
  gap: var(--space-2);
}

@media (max-width: 767px) {
  .drive-media__footer {
    flex-direction: column;
  }

  .drive-media__footer :deep(.el-button) {
    width: 100%;
    margin-left: 0;
  }
}
</style>
