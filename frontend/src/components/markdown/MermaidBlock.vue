<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, watch } from 'vue'

/**
 * Mermaid 渲染单元
 *
 * 懒加载策略：只有真正存在 mermaid 块时才动态 import mermaid，
 * 页面没有 mermaid 代码块时 mermaid 的代码根本不会被下载
 *
 * 渲染位置：管线把 mermaid 代码块替换成了 `.mermaid-slot` 占位容器，
 * 本组件通过 `data-mermaid-index` 找到占位容器，把 SVG 塞进去 ——
 * 图表出现在代码块的**原位**，不会出现「原始代码块 + 图表」同时显示的情况
 */

const props = defineProps<{
  /** mermaid 源码 */
  source: string
  /** 本块在页面中的顺序号，对应占位容器的 data-mermaid-index */
  index: number
  /** 承载 markdown HTML 的容器元素 */
  container?: HTMLElement | null
}>()

/** mermaid 的动态 import 与初始化用同一个 promise 缓存，避免每块都初始化 */
let mermaidPromise: Promise<typeof import('mermaid')> | null = null

function loadMermaid(): Promise<typeof import('mermaid')> {
  if (!mermaidPromise) {
    mermaidPromise = import('mermaid').then((mod) => {
      const mermaid = mod.default
      mermaid.initialize({
        startOnLoad: false,
        securityLevel: 'strict',
        theme: 'default',
      })
      return mod
    })
  }
  return mermaidPromise
}

/** 渲染出的 SVG */
const svg = ref('')
/** 渲染失败时的错误信息 */
const failed = ref(false)
/** 是否正在渲染 */
const rendering = ref(false)
/** 每次渲染的自增序号，丢弃过期的异步结果 */
let renderSeq = 0

async function render(): Promise<void> {
  const seq = ++renderSeq
  rendering.value = true
  failed.value = false
  svg.value = ''

  try {
    const mod = await loadMermaid()
    if (seq !== renderSeq) return

    const { default: mermaid } = mod
    // mermaid 的 render 会往 DOM 里插入临时节点，id 必须唯一
    const id = `mermaid-jiD-${seq}-${Math.random().toString(36).slice(2, 8)}`
    const { svg: rendered } = await mermaid.render(id, props.source)
    if (seq !== renderSeq) return

    svg.value = rendered
  } catch {
    // 图表写错不会白屏，降级为代码块显示源码
    if (seq !== renderSeq) return
    failed.value = true
  } finally {
    if (seq === renderSeq) rendering.value = false
  }
}

onMounted(() => {
  void render()
})

// 源码变化时重建，避免重复渲染叠加
watch(() => props.source, () => {
  void render()
})

onBeforeUnmount(() => {
  // 递增序号让在途的异步渲染结果作废
  renderSeq += 1
})
</script>

<template>
  <div
    class="mermaid-block"
    :class="{ 'mermaid-block--failed': failed }"
    :data-mermaid-index="index"
  >
    <div v-if="rendering" class="mermaid-block__loading">图表加载中…</div>

    <!-- eslint-disable-next-line vue/no-v-html -- 只渲染 mermaid 自己产出的 SVG -->
    <div v-else-if="svg" class="mermaid-block__content" v-html="svg" />

    <template v-else-if="failed">
      <p class="mermaid-block__hint">图表渲染失败，已显示源码</p>
      <pre><code>{{ source }}</code></pre>
    </template>
  </div>
</template>

<style scoped>
.mermaid-block {
  margin: 0 0 var(--space-4);
  padding: var(--space-4);
  border: 1px solid var(--color-border-light);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
  overflow-x: auto;
}

.mermaid-block--failed {
  background-color: var(--color-bg-subtle);
}

.mermaid-block__loading {
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.mermaid-block__content :deep(svg) {
  max-width: 100%;
  height: auto;
}

.mermaid-block__hint {
  margin-bottom: var(--space-2);
  font-size: var(--font-size-caption);
  color: var(--color-danger);
}

.mermaid-block pre {
  margin: 0;
  overflow-x: auto;
}

.mermaid-block code {
  font-family: var(--font-mono);
  font-size: var(--font-size-caption);
  color: var(--color-text-primary);
  white-space: pre;
}
</style>
