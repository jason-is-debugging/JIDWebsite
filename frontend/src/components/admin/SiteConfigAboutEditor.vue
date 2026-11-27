<script setup lang="ts">
import MarkdownEditor from '@/components/markdown/MarkdownEditor.vue'
import type { MarkdownEditorLayout } from '@/types/markdown'

/**
 * 关于页正文编辑器
 *
 * 布局状态（只写 / 只预览 / 并排）留在这一层 ——
 * 它只影响这个编辑器，页面层不需要知道。
 */

const props = defineProps<{
  /** Markdown 源文 */
  modelValue: string
  /** 编辑器布局 */
  layout: MarkdownEditorLayout
  /** 移动端 —— 强制只写 */
  mobile: boolean
}>()

const emit = defineEmits<{
  'update:modelValue': [value: string]
  'update:layout': [value: MarkdownEditorLayout]
}>()
</script>

<template>
  <section id="about" class="site-config-about-editor">
    <h2 class="site-config-about-editor__group-title">关于页正文</h2>
    <p class="site-config-about-editor__group-desc">
      用 Markdown 编写，右侧预览与前台渲染效果完全一致。
    </p>

    <MarkdownEditor
      :model-value="props.modelValue"
      :layout="props.layout"
      :mobile="props.mobile"
      @update:model-value="(v: string) => emit('update:modelValue', v)"
      @update:layout="(v: MarkdownEditorLayout) => emit('update:layout', v)"
    />
  </section>
</template>

<style scoped>
.site-config-about-editor__group-title {
  font-size: var(--font-size-h2);
  font-weight: 600;
  line-height: 32px;
}

.site-config-about-editor__group-desc {
  margin: var(--space-1) 0 var(--space-5);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}
</style>
