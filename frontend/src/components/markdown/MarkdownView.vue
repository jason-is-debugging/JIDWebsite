<script setup lang="ts">
import { nextTick, onMounted, ref, watch } from 'vue'
import type { HLJSApi } from 'highlight.js'
import MermaidBlock from './MermaidBlock.vue'
import { renderMarkdown, stripMermaidBlocks } from './markdownPipeline'
import type { HeadingAnchor, MarkdownRenderOptions } from '@/types/markdown'

/**
 * 全站唯一的 Markdown 渲染入口
 *
 * 四处复用：关于页正文、网盘 Markdown 预览（阶段二）、博客详情（阶段三）、后台编辑预览（阶段一）
 * 四条路径共用同一个组件、同一套安全过滤、同一个样式
 */

const props = withDefaults(
  defineProps<{
    /** Markdown 源文 */
    source: string
    /** 渲染选项覆盖，默认用全站统一值 */
    options?: Partial<MarkdownRenderOptions>
    /** 预览异步渲染时用 */
    loading?: boolean
  }>(),
  {
    options: () => ({}),
    loading: false,
  },
)

const emit = defineEmits<{
  /** 渲染完成，payload 为标题锚点列表（阶段三侧边目录用它建 TOC） */
  ready: [headings: HeadingAnchor[]]
}>()

/** 渲染后的安全 HTML */
const html = ref('')
/** mermaid 块列表 —— 为空时完全不加载 mermaid */
const mermaidBlocks = ref<{ index: number; source: string }[]>([])
/** 容器元素，用于注入代码块复制按钮 */
const rootRef = ref<HTMLElement | null>(null)

/** 异步高亮器，动态 import 避免首屏加载 hljs 全部语言 */
let highlighterPromise: Promise<HLJSApi> | null = null

function loadHighlighter(): Promise<HLJSApi> {
  if (!highlighterPromise) {
    highlighterPromise = import('highlight.js').then((mod) => mod.default)
  }
  return highlighterPromise
}

/**
 * 给代码块加复制按钮
 * 高亮异步完成后再执行，DOM 已就绪
 */
async function enhanceCodeBlocks(): Promise<void> {
  const root = rootRef.value
  if (!root) return

  const pres = Array.from(root.querySelectorAll('pre'))
  if (pres.length === 0) return

  let hljs: HLJSApi | null = null
  try {
    hljs = await loadHighlighter()
  } catch {
    // 高亮失败不影响代码显示，只是不做语法着色
  }

  for (const pre of pres) {
    const code = pre.querySelector('code')
    if (!code) continue

    if (hljs) {
      try {
        const language = Array.from(code.classList)
          .find((cls) => cls.startsWith('language-'))
          ?.replace('language-', '')
        const highlighted = language && hljs.getLanguage(language)
          ? hljs.highlight(code.textContent ?? '', { language })
          : hljs.highlightAuto(code.textContent ?? '')
        code.innerHTML = highlighted.value
      } catch {
        // 高亮某个块失败时保留原文
      }
    }

    // 复制按钮
    if (pre.querySelector('.code-copy-btn')) continue
    const button = document.createElement('button')
    button.type = 'button'
    button.className = 'code-copy-btn'
    button.textContent = '复制'
    // 无障碍：屏幕阅读器要能知道这是复制哪个代码块的按钮
    button.setAttribute('aria-label', '复制代码')
    button.addEventListener('click', () => {
      const text = code.textContent ?? ''
      void navigator.clipboard?.writeText(text).then(() => {
        button.textContent = '已复制'
        window.setTimeout(() => {
          button.textContent = '复制'
        }, 2000)
      })
    })
    pre.appendChild(button)
  }
}

/** 执行一次完整渲染 */
function runRender(): void {
  const result = renderMarkdown(props.source, props.options)
  // mermaid 块要从 HTML 里摘掉，否则原始代码块会和图表同时显示（审计 G-3）
  const stripped = stripMermaidBlocks(result.html)
  html.value = stripped.html
  mermaidBlocks.value = stripped.blocks

  // 高亮与复制按钮在 DOM 更新后异步执行
  void nextTick().then(() => {
    void enhanceCodeBlocks()
  })

  emit('ready', result.headings)
}

onMounted(runRender)

watch(
  () => props.source,
  () => {
    runRender()
  },
)

/**
 * options 是对象 props，引用变了才需要重渲染
 * 单独一个 watch，避免和 source 的 watch 混在一起时数组每次都是新引用
 */
watch(
  () => props.options,
  () => {
    runRender()
  },
  { deep: true },
)
</script>

<template>
  <div class="markdown-view">
    <div v-if="loading" class="markdown-view__skeleton">
      <span class="markdown-view__skeleton-line markdown-view__skeleton-line--title" />
      <span class="markdown-view__skeleton-line" />
      <span class="markdown-view__skeleton-line markdown-view__skeleton-line--short" />
    </div>

    <template v-else>
      <!--
        v-html 只用于经过 markdownPipeline（含 DOMPurify 清洗）产出的 HTML
        禁止任何未经管线的 HTML 走 v-html

        mermaid 代码块已被管线替换成 .mermaid-slot 占位容器，
        MermaidBlock 通过 data-mermaid-index 找到自己的位置并原位渲染，
        不会出现「原始代码块 + 图表」同时显示的情况
      -->
      <!-- eslint-disable-next-line vue/no-v-html -->
      <div ref="rootRef" class="markdown-body" v-html="html" />

      <!--
        mermaid 渲染单元：组件内部按需懒加载 mermaid，
        页面没有 mermaid 代码块时 mermaid 的代码根本不会被下载
      -->
      <MermaidBlock
        v-for="block in mermaidBlocks"
        :key="block.index"
        :source="block.source"
        :index="block.index"
        :container="rootRef"
      />
    </template>
  </div>
</template>

<style scoped>
.markdown-view__skeleton {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-4) 0;
}

.markdown-view__skeleton-line {
  display: block;
  height: 12px;
  border-radius: var(--radius-sm);
  background-color: var(--color-bg-subtle);
}

.markdown-view__skeleton-line--title {
  width: 40%;
  height: 20px;
}

.markdown-view__skeleton-line--short {
  width: 60%;
}
</style>
