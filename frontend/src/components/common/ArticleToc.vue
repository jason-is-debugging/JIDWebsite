<script setup lang="ts">
import type { HeadingAnchor } from '@/types/markdown'

/**
 * 侧边目录 —— 层级列表 + 当前章节高亮 + 锚点跳转
 *
 * ⚠️ **高亮由外部传入** —— 滚动跟随的计算在 `useToc` 里（composable）。
 *    组件只管渲染与响应点击。
 *
 * ⚠️ **高亮不只靠颜色** —— 文字加粗 + 左侧竖条 + 背景色，三重区分
 *    （设计基调 §八「颜色非唯一信息」）。
 */

withDefaults(
  defineProps<{
    /** 标题锚点列表 —— 由 `MarkdownView` 的 `ready` 事件提供 */
    headings: HeadingAnchor[]
    /** 当前高亮的标题 id */
    activeId: string
    /** 标题 */
    title?: string
  }>(),
  {
    title: '目录',
  },
)

const emit = defineEmits<{
  /** 点击某个标题 */
  navigate: [id: string]
}>()
</script>

<template>
  <nav v-if="headings.length > 0" class="article-toc" aria-label="目录">
    <h2 class="article-toc__title">{{ title }}</h2>

    <ol class="article-toc__list">
      <li
        v-for="heading in headings"
        :key="heading.id"
        class="article-toc__item"
        :class="[`article-toc__item--h${heading.level}`, { 'article-toc__item--active': heading.id === activeId }]"
      >
        <!--
          ⚠️ 用 `<button>` 而不是 `<a href="#...">` ——
             跳转由页面统一处理（要管焦点管理与 hash 替换），
             浏览器默认的锚点跳转不会做这些。
        -->
        <button
          type="button"
          class="article-toc__link"
          :aria-current="heading.id === activeId ? 'true' : undefined"
          @click="emit('navigate', heading.id)"
        >
          {{ heading.text }}
        </button>
      </li>
    </ol>
  </nav>
</template>

<style scoped>
.article-toc {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.article-toc__title {
  margin: 0;
  font-size: var(--font-size-caption);
  font-weight: 600;
  color: var(--color-text-secondary);
}

.article-toc__list {
  margin: 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  /* ⚠️ 层级线 —— 用一条竖线表示层级 */
  border-left: 1px solid var(--color-border-lighter);
}

.article-toc__item {
  margin: 0;
}

/* 层级缩进 */
.article-toc__item--h1 {
  padding-left: 0;
}

.article-toc__item--h2 {
  padding-left: var(--space-3);
}

.article-toc__item--h3 {
  padding-left: var(--space-5);
}

.article-toc__item--h4 {
  padding-left: var(--space-6);
}

.article-toc__link {
  display: block;
  width: 100%;
  padding: var(--space-1) var(--space-2);
  border: none;
  border-radius: var(--radius-sm);
  background: none;
  color: var(--color-text-secondary);
  font-size: var(--font-size-micro);
  line-height: var(--line-height-body);
  text-align: left;
  cursor: pointer;
  transition:
    color var(--duration-fast) var(--ease-standard),
    background-color var(--duration-fast) var(--ease-standard);
  /* ⚠️ **目录条目文字换行，不省略** —— 省略会隐藏信息 */
  overflow-wrap: anywhere;
}

.article-toc__link:hover {
  color: var(--color-text-primary);
  background-color: var(--color-bg-subtle);
}

.article-toc__link:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

/* 选中态 —— 文字加粗 + 主色 + 背景，三重区分 */
.article-toc__item--active .article-toc__link {
  color: var(--color-primary);
  font-weight: 600;
  background-color: var(--color-primary-light-9);
  box-shadow: inset 2px 0 0 var(--color-primary);
}
</style>
