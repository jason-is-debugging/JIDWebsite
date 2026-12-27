<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import MarkdownEditor from '@/components/markdown/MarkdownEditor.vue'
import MarkdownView from '@/components/markdown/MarkdownView.vue'
import { useDialogWidth } from '@/composables/useDialogWidth'
import { useMediaQuery } from '@/composables/useMediaQuery'
import { updateDriveFileContent, readDriveFileContent } from '@/api/phaseFour'
import type { DriveNodeDetail } from '@/types/drive'

/**
 * 后台网盘 Markdown 在线编辑器（N-07 / N-08）
 *
 * ⚠️ 保存保护：打开时拉最新原文，保存前可预览；失败保留本地草稿、不写坏原文件。
 * ⚠️ 预览复用全站唯一的 MarkdownView（与 MarkdownEditor 内部一致）。
 */

const props = defineProps<{
  modelValue: boolean
  node: DriveNodeDetail | null
}>()

const emit = defineEmits<{
  'update:modelValue': [boolean]
  saved: []
}>()

const isMobile = useMediaQuery('(max-width: 767px)')
const dialogWidth = useDialogWidth('960px')

const draft = ref('')
const original = ref('')
const loading = ref(false)
const saving = ref(false)
const error = ref<string | null>(null)
const showPreview = ref(false)

const hasChanges = computed(() => draft.value !== original.value)

watch(
  () => [props.modelValue, props.node?.id] as const,
  async ([open, id]) => {
    if (!open || id === undefined) return
    loading.value = true
    error.value = null
    showPreview.value = false
    draft.value = ''
    original.value = ''
    try {
      original.value = (await readDriveFileContent(id)).content
      draft.value = original.value
    } catch {
      error.value = '读取文件失败，请检查网络后重试'
    } finally {
      loading.value = false
    }
  },
)

async function handleSave(): Promise<void> {
  if (!props.node) return
  saving.value = true
  error.value = null
  try {
    await updateDriveFileContent(props.node.id, draft.value)
    original.value = draft.value
    emit('saved')
    emit('update:modelValue', false)
  } catch {
    // ⚠️ 失败时保留已编辑内容，原文件未被修改
    error.value = '保存失败，原文件未被修改。请重试或稍后再试。'
  } finally {
    saving.value = false
  }
}

function revert(): void {
  draft.value = original.value
  error.value = null
}
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    :title="node ? `编辑 Markdown：${node.name}` : '编辑 Markdown'"
    :width="dialogWidth"
    :close-on-click-modal="!saving"
    append-to-body
    @update:model-value="emit('update:modelValue', $event)"
  >
    <div class="drive-md-editor">
      <p v-if="error" class="drive-md-editor__error">{{ error }}</p>
      <p v-if="loading" class="drive-md-editor__hint">正在读取文件内容…</p>

      <template v-else>
        <div class="drive-md-editor__switch">
          <el-button size="small" @click="showPreview = !showPreview">
            {{ showPreview ? '返回编辑' : '保存前预览' }}
          </el-button>
        </div>

        <MarkdownEditor v-if="!showPreview" v-model="draft" :mobile="isMobile" layout="split" />
        <div v-else class="drive-md-editor__preview">
          <MarkdownView :source="draft" />
        </div>
      </template>
    </div>

    <template #footer>
      <div class="drive-md-editor__footer">
        <el-button :disabled="loading || saving" @click="revert">放弃修改</el-button>
        <el-button :disabled="loading" @click="emit('update:modelValue', false)">关闭</el-button>
        <el-button
          type="primary"
          :loading="saving"
          :disabled="loading || !hasChanges"
          @click="handleSave"
        >
          保存
        </el-button>
      </div>
    </template>
  </el-dialog>
</template>

<style scoped>
.drive-md-editor {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.drive-md-editor__error {
  margin: 0;
  font-size: var(--font-size-caption);
  color: var(--color-danger);
}

.drive-md-editor__hint {
  padding: var(--space-6) 0;
  text-align: center;
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.drive-md-editor__switch {
  display: flex;
  justify-content: flex-end;
}

.drive-md-editor__preview {
  padding: var(--space-4);
  border: 1px solid var(--color-border-light);
  border-radius: var(--radius-md);
  max-height: 60vh;
  overflow-y: auto;
}

.drive-md-editor__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-2);
}

@media (max-width: 767px) {
  .drive-md-editor__footer {
    flex-direction: column;
  }

  .drive-md-editor__footer :deep(.el-button) {
    width: 100%;
    margin-left: 0;
  }
}
</style>
