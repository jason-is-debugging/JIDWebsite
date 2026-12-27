<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import MarkdownView from '@/components/markdown/MarkdownView.vue'
import type { MarkdownEditorLayout } from '@/types/markdown'

/**
 * Markdown 源码编辑 + 实时预览
 *
 * 自研轻量版（不引入第三方编辑器依赖）：
 *   - textarea + 一排 28px 图标工具栏
 *   - 工具栏只插入 Markdown 标记，不做输入态语法高亮
 *   - 三种布局切换：只写 / 只预览 / 并排（桌面默认并排，移动端默认只写）
 *   - 预览防抖 300ms，避免每敲一个字都跑一遍 markdown-it + 过滤
 *
 * 预览走统一的 MarkdownView，与前台渲染效果完全一致
 */

/** 编辑布局 */
export type { MarkdownEditorLayout }

const props = withDefaults(
  defineProps<{
    /** Markdown 源码（v-model） */
    modelValue: string
    /** 初始布局 */
    layout?: MarkdownEditorLayout
    /** 是否为移动端 —— 移动端默认只写 */
    mobile?: boolean
    /** 源码字符上限提示 */
    maxLength?: number
    /**
     * 请求插入图片
     *
     * ⚠️ **编辑器不直接依赖网盘** —— 它是阶段一就写好的通用组件
     *    （四处复用）。上传是博客后台特有的（要选网盘目录），
     *    由页面注入回调。
     *
     * ⚠️ **不传这个 prop 时图片按钮置灰** —— 没接入上传流程时
     *    不该给一个点了没反应的按钮。
     */
    onImageRequest?: () => void
  }>(),
  {
    layout: 'split',
    mobile: false,
    maxLength: 100000,
    onImageRequest: undefined,
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: string]
  'update:layout': [value: MarkdownEditorLayout]
}>()

/** 当前布局 —— 移动端忽略传入的 layout，强制只写 */
const currentLayout = ref<MarkdownEditorLayout>(props.mobile ? 'write' : props.layout)

/** 移动端切到只读布局时，切回只写 */
watch(
  () => props.mobile,
  (isMobile) => {
    if (isMobile) {
      currentLayout.value = 'write'
    } else {
      currentLayout.value = props.layout
    }
  },
)

/** 防抖后的预览源 */
const previewSource = ref(props.modelValue)

/** 防抖句柄 */
let timer: number | undefined

/** 输入 300ms 后再更新预览 */
function schedulePreview(): void {
  window.clearTimeout(timer)
  timer = window.setTimeout(() => {
    previewSource.value = props.modelValue
  }, 300)
}

watch(
  () => props.modelValue,
  () => {
    schedulePreview()
  },
)

onBeforeUnmount(() => {
  window.clearTimeout(timer)
})

/** textarea 引用，工具栏插入标记后要重新聚焦 */
const textareaRef = ref<HTMLTextAreaElement | null>(null)

/** 当前光标位置，插入标记时用 */
const selectionStart = ref(0)
const selectionEnd = ref(0)

function onSelect(event: Event): void {
  const target = event.target as HTMLTextAreaElement
  selectionStart.value = target.selectionStart
  selectionEnd.value = target.selectionEnd
}

/**
 * 在选区插入 Markdown 标记
 *
 * 有选中内容时包裹选区，没有选区时插入占位符并把光标停在占位符上，
 * 用户直接打字就能替换
 */
function insert(before: string, after = '', placeholder = ''): void {
  const source = props.modelValue
  const start = selectionStart.value
  const end = selectionEnd.value
  const selected = source.slice(start, end)

  let text: string
  let caretStart: number
  let caretEnd: number

  if (selected) {
    text = before + selected + after
    caretStart = start + before.length
    caretEnd = caretStart + selected.length
  } else {
    text = before + placeholder + after
    caretStart = start + before.length
    caretEnd = caretStart + placeholder.length
  }

  emit('update:modelValue', source.slice(0, start) + text + source.slice(end))

  // 等 DOM 更新后把光标放回选区
  window.setTimeout(() => {
    const el = textareaRef.value
    if (!el) return
    el.focus()
    el.setSelectionRange(caretStart, caretEnd)
  }, 0)
}

/** 插入一行前缀（标题 / 列表 / 引用） */
function insertLinePrefix(prefix: string): void {
  const source = props.modelValue
  const start = selectionStart.value
  const end = selectionEnd.value

  // 找到当前行行首
  const lineStart = source.lastIndexOf('\n', start - 1) + 1
  const lineEnd = source.indexOf('\n', end) === -1 ? source.length : source.indexOf('\n', end)
  const line = source.slice(lineStart, lineEnd)

  const prefixed = line
    .split('\n')
    .map((l) => prefix + l)
    .join('\n')

  emit('update:modelValue', source.slice(0, lineStart) + prefixed + source.slice(lineEnd))

  window.setTimeout(() => {
    const el = textareaRef.value
    if (!el) return
    el.focus()
    el.setSelectionRange(lineStart, lineStart + prefixed.length)
  }, 0)
}

/** 插入分割线 —— 独占一行，前后各留一个空行 */
function insertDivider(): void {
  const source = props.modelValue
  const start = selectionStart.value
  const before = source.slice(0, start)
  const after = source.slice(start)
  const prefix = before.endsWith('\n\n') || before === '' ? '' : before.endsWith('\n') ? '\n' : '\n\n'
  const suffix = after.startsWith('\n') ? '' : '\n'
  emit('update:modelValue', `${before}${prefix}---\n${suffix}${after}`)
}

/** 工具栏按钮定义 —— 图标与插入行为集中在一处 */
interface ToolbarItem {
  key: string
  label: string
  icon: string
  /** 置灰且不响应点击 */
  disabled?: boolean
  /** 置灰原因（tooltip） */
  hint?: string
  action: () => void
}

/**
 * 插入 Mermaid 围栏
 *
 * ⚠️ **只是插一个代码围栏** —— 不走后端，也不做任何图表生成。
 *    渲染由 `MarkdownView` 里的 `MermaidBlock` 懒加载完成。
 */
function insertMermaid(): void {
  insert('\n```mermaid\n', '\n```\n', 'flowchart TD\n  A --> B')
}

const toolbarItems: ToolbarItem[] = [
  { key: 'h1', label: '一级标题', icon: 'Memo', action: () => insertLinePrefix('# ') },
  { key: 'h2', label: '二级标题', icon: 'Memo', action: () => insertLinePrefix('## ') },
  { key: 'h3', label: '三级标题', icon: 'Memo', action: () => insertLinePrefix('### ') },
  { key: 'bold', label: '加粗', icon: 'EditPen', action: () => insert('**', '**', '加粗文本') },
  { key: 'italic', label: '斜体', icon: 'Brush', action: () => insert('*', '*', '斜体文本') },
  {
    key: 'quote',
    label: '引用',
    icon: 'ChatLineSquare',
    action: () => insertLinePrefix('> '),
  },
  {
    key: 'code',
    label: '代码块',
    icon: 'Cpu',
    action: () => insert('\n```\n', '\n```\n', '代码'),
  },
  {
    key: 'mermaid',
    label: 'Mermaid 图表',
    icon: 'Share',
    action: insertMermaid,
  },
  {
    key: 'table',
    label: '表格',
    icon: 'Grid',
    action: () => insert('\n| 列一 | 列二 |\n| --- | --- |\n| 值 | 值 |\n', '', ''),
  },
  { key: 'link', label: '链接', icon: 'Link', action: () => insert('[', '](https://)', '链接文字') },
  {
    key: 'image',
    label: '图片',
    icon: 'Picture',
    // ⚠️ **阶段二已开放上传** —— 之前这里是 `disabled: true`，
    //    提示写着「网盘图片上传将在阶段二开放」（需求 C-10 的遗留缺口）。
    //    现在由页面注入上传回调；没注入时置灰并说明原因。
    disabled: props.onImageRequest === undefined,
    hint: props.onImageRequest === undefined ? '当前上下文不支持图片上传' : '上传到网盘后插入',
    action: () => props.onImageRequest?.(),
  },
  { key: 'divider', label: '分割线', icon: 'Minus', action: insertDivider },
]

/** 字数统计 */
const charCount = computed(() => props.modelValue.length)

/** 是否超长 */
const overLimit = computed(() => charCount.value > props.maxLength)

function onLayoutChange(value: string | number | boolean | undefined): void {
  if (value === 'write' || value === 'preview' || value === 'split') {
    // ⚠️ **移动端不接受「并排」** —— 按钮已经隐藏了，
    //    这里再挡一道是为了防住「布局从桌面切到移动端时」
    //    遗留的 split 状态（CSS 会强制单列，视觉上等于只写）。
    if (value === 'split' && props.mobile) return
    currentLayout.value = value
    emit('update:layout', value)
  }
}
</script>

<template>
  <div class="markdown-editor">
    <!-- 工具栏 -->
    <div class="markdown-editor__toolbar">
      <div class="markdown-editor__tools">
        <el-tooltip
          v-for="item in toolbarItems"
          :key="item.key"
          :content="item.hint ?? item.label"
          placement="top"
        >
          <button
            type="button"
            class="markdown-editor__tool"
            :class="{ 'markdown-editor__tool--disabled': item.disabled }"
            :disabled="item.disabled"
            :aria-label="item.label"
            @click="item.action"
          >
            <el-icon><component :is="item.icon" /></el-icon>
          </button>
        </el-tooltip>
      </div>

      <div class="markdown-editor__meta">
        <el-radio-group
          :model-value="currentLayout"
          size="small"
          @update:model-value="onLayoutChange"
        >
          <el-radio-button value="write">只写</el-radio-button>
          <el-radio-button value="preview">只预览</el-radio-button>
          <!--
            ⚠️ **移动端不渲染「并排」** ——
               375px 下每半只有 ~187px，CSS 又强制单列，
               点它看起来什么都没变 —— **误导性 UI**。
               给一个点了没区别的选项比不给更糟。
          -->
          <el-radio-button v-if="!mobile" value="split">并排</el-radio-button>
        </el-radio-group>

        <span
          class="markdown-editor__count"
          :class="{ 'markdown-editor__count--over': overLimit }"
        >
          {{ charCount }} / {{ maxLength }}
        </span>
      </div>
    </div>

    <!-- 编辑区 + 预览区 -->
    <div class="markdown-editor__panels" :class="`markdown-editor__panels--${currentLayout}`">
      <div v-if="currentLayout !== 'preview'" class="markdown-editor__source">
        <textarea
          ref="textareaRef"
          class="markdown-editor__textarea"
          :value="modelValue"
          placeholder="在这里写 Markdown…"
          spellcheck="false"
          @input="(e: Event) => emit('update:modelValue', (e.target as HTMLTextAreaElement).value)"
          @select="onSelect"
          @click="onSelect"
          @keyup="onSelect"
        />
      </div>

      <div v-if="currentLayout !== 'write'" class="markdown-editor__preview">
        <MarkdownView :source="previewSource" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.markdown-editor {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.markdown-editor__toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  flex-wrap: wrap;
}

.markdown-editor__tools {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-wrap: wrap;
}

/* 工具栏按钮 28px —— 与设计稿一致 */
.markdown-editor__tool {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  padding: 0;
  border: none;
  border-radius: var(--radius-sm);
  background-color: transparent;
  color: var(--color-text-regular);
  font-size: 15px;
  cursor: pointer;
  transition:
    background-color var(--duration-fast) var(--ease-standard),
    color var(--duration-fast) var(--ease-standard);
}

.markdown-editor__tool:hover:not(:disabled) {
  background-color: var(--color-primary-light-9);
  color: var(--color-primary);
}

.markdown-editor__tool--disabled,
.markdown-editor__tool:disabled {
  color: var(--color-text-placeholder);
  cursor: not-allowed;
}

.markdown-editor__meta {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.markdown-editor__count {
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.markdown-editor__count--over {
  color: var(--color-danger);
}

.markdown-editor__panels {
  display: grid;
  gap: var(--space-4);
}

.markdown-editor__panels--split {
  grid-template-columns: 1fr 1fr;
}

.markdown-editor__source,
.markdown-editor__preview {
  min-width: 0;
}

.markdown-editor__textarea {
  width: 100%;
  min-height: 420px;
  padding: var(--space-4);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
  color: var(--color-text-primary);
  font-family: var(--font-mono);
  font-size: var(--font-size-caption);
  line-height: 1.7;
  resize: vertical;
  transition: border-color var(--duration-fast) var(--ease-standard);
}

.markdown-editor__textarea:focus {
  outline: none;
  border-color: var(--color-primary);
  box-shadow: 0 0 0 1px var(--color-primary) inset;
}

.markdown-editor__preview {
  padding: var(--space-4);
  border: 1px solid var(--color-border-light);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
  max-height: 560px;
  overflow-y: auto;
}

@media (max-width: 767px) {
  /* 移动端不并排，只写 + 通过顶部 Tab 切预览 */
  .markdown-editor__panels--split {
    grid-template-columns: 1fr;
  }

  .markdown-editor__textarea {
    min-height: 320px;
  }

  .markdown-editor__toolbar {
    gap: var(--space-2);
  }
}
</style>
