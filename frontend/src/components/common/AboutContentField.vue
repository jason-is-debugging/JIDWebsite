<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import MarkdownView from '@/components/markdown/MarkdownView.vue'

/**
 * 关于页正文编辑字段：Markdown 编辑区 + 实时预览
 *
 * 预览走统一渲染组件（与前台完全一致），输入防抖 300ms 后再渲染，
 * 避免每敲一个字都跑一次 markdown-it + 过滤
 */

const props = defineProps<{
  /** Markdown 源文（v-model） */
  modelValue: string | null
  /** 编辑布局 */
  layout: 'write' | 'preview' | 'split'
}>()

const emit = defineEmits<{
  'update:modelValue': [value: string | null]
  'update:layout': [value: 'write' | 'preview' | 'split']
}>()

/** 防抖后的预览源 */
const previewSource = ref(props.modelValue ?? '')

/** 防抖句柄 */
let timer: number | undefined

/** 输入 300ms 后再更新预览 */
function scheduleUpdate(): void {
  window.clearTimeout(timer)
  timer = window.setTimeout(() => {
    previewSource.value = props.modelValue ?? ''
  }, 300)
}

// 源码变化时同步防抖更新
watch(
  () => props.modelValue,
  () => {
    scheduleUpdate()
  },
)

onBeforeUnmount(() => {
  window.clearTimeout(timer)
})

function onInput(value: string): void {
  emit('update:modelValue', value)
}

function onLayoutChange(value: string | number | boolean | undefined): void {
  if (value === 'write' || value === 'preview' || value === 'split') {
    emit('update:layout', value)
  }
}

/** 字数统计 */
const charCount = computed(() => (props.modelValue ?? '').length)
</script>

<template>
  <div class="about-content-field">
    <div class="about-content-field__toolbar">
      <el-radio-group :model-value="layout" size="small" @update:model-value="onLayoutChange">
        <el-radio-button value="write">只写</el-radio-button>
        <el-radio-button value="preview">只预览</el-radio-button>
        <el-radio-button value="split">并排</el-radio-button>
      </el-radio-group>

      <span class="about-content-field__count">{{ charCount }} / 100000</span>
    </div>

    <div class="about-content-field__panels" :class="`about-content-field__panels--${layout}`">
      <div v-if="layout !== 'preview'" class="about-content-field__editor">
        <el-input
          :model-value="modelValue ?? ''"
          type="textarea"
          :rows="18"
          resize="vertical"
          placeholder="在这里写 Markdown…"
          @update:model-value="onInput"
        />
      </div>

      <div v-if="layout !== 'write'" class="about-content-field__preview">
        <div class="about-content-field__preview-inner">
          <MarkdownView :source="previewSource" />
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.about-content-field {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.about-content-field__toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.about-content-field__count {
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.about-content-field__panels {
  display: grid;
  gap: var(--space-4);
}

.about-content-field__panels--split {
  grid-template-columns: 1fr 1fr;
}

.about-content-field__editor,
.about-content-field__preview {
  min-width: 0;
}

.about-content-field__preview {
  padding: var(--space-4);
  border: 1px solid var(--color-border-light);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
}

.about-content-field__preview-inner {
  max-height: 480px;
  overflow-y: auto;
}

@media (max-width: 767px) {
  /* 移动端不并排，默认只写，预览通过顶部切换 */
  .about-content-field__panels--split {
    grid-template-columns: 1fr;
  }
}
</style>
