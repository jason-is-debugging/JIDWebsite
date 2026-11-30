<script setup lang="ts">
import { computed } from 'vue'
import ArticleMeta from '@/components/common/ArticleMeta.vue'
import { isSafeCoverUrl, resolveCoverUrl } from '@/api/blog'
import { highlightText } from '@/utils/blogHighlight'
import type { Article } from '@/types/blog'

/**
 * 访客文章卡片 —— 列表页与搜索页共用
 *
 * ⚠️ **无封面时纯文字卡片** —— `coverUrl === null` 时不渲染 `<img>`，
 *    不留空白块（判据是 `coverUrl`，不是 `coverNodeId`）。
 *
 * ⚠️ **外部地址再校验一次协议** —— 后端限了 http/https，
 *    但外部地址是管理员填的、却展示给访客，前端再拦一道。
 */

const props = withDefaults(
  defineProps<{
    /** 文章 */
    article: Article
    /** 搜索关键词 —— 非空时标题与摘要高亮命中词 */
    keyword?: string
    /** 阅读时长。列表页没有这个字段 */
    readingMinutes?: number | null
  }>(),
  {
    keyword: '',
    readingMinutes: null,
  },
)

const emit = defineEmits<{
  /** 点击分类 */
  'filter-category': [slug: string]
  /** 点击标签 */
  'filter-tag': [slug: string]
}>()

/**
 * 封面地址
 *
 * ⚠️ **判据是 `coverUrl`** —— `coverNodeId` 可能是悬空引用（节点被删了但引用还在）。
 */
const coverSrc = computed(() => {
  const raw = props.article.coverUrl
  if (raw === null) return null
  if (!isSafeCoverUrl(raw)) return null
  return resolveCoverUrl(raw)
})

/** 高亮后的标题 —— 空关键词时为 null（走普通文本插值） */
const highlightedTitle = computed(() =>
  props.keyword === '' ? null : highlightText(props.article.title, props.keyword),
)

/** 高亮后的摘要 */
const highlightedSummary = computed(() =>
  props.keyword === '' ? null : highlightText(props.article.summary, props.keyword),
)
</script>

<template>
  <article class="article-card">
    <!--
      ⚠️ **无封面时整块不渲染** —— 不留空白块
      ⚠️ 装饰性图片 alt 为空 —— 标题已经表达了内容
    -->
    <div v-if="coverSrc !== null" class="article-card__cover">
      <img :src="coverSrc" alt="" loading="lazy" class="article-card__cover-img" />
    </div>

    <div class="article-card__body">
      <h3 class="article-card__title">
        <!--
          ⚠️ **v-html 只用于 highlightText() 的产物** ——
             该函数内部已转义所有原始文本，只额外插入固定的 <mark> 标签。
             这是全站唯一允许的新增 v-html 位置。
        -->
        <!-- eslint-disable-next-line vue/no-v-html -->
        <span v-if="highlightedTitle !== null" v-html="highlightedTitle" />
        <template v-else>{{ article.title }}</template>
      </h3>

      <p v-if="article.summary" class="article-card__summary">
        <!-- eslint-disable-next-line vue/no-v-html -->
        <span v-if="highlightedSummary !== null" v-html="highlightedSummary" />
        <template v-else>{{ article.summary }}</template>
      </p>

      <ArticleMeta
        :article="article"
        :reading-minutes="readingMinutes"
        @filter-category="emit('filter-category', $event)"
        @filter-tag="emit('filter-tag', $event)"
      />
    </div>
  </article>
</template>

<style scoped>
.article-card {
  display: flex;
  gap: var(--space-4);
  padding: var(--space-4);
  border: 1px solid var(--color-border-lighter);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
  transition: border-color var(--duration-fast) var(--ease-standard);
}

.article-card:hover {
  border-color: var(--color-border);
}

.article-card__cover {
  flex-shrink: 0;
  width: 200px;
  aspect-ratio: 16 / 9;
  overflow: hidden;
  border-radius: var(--radius-sm);
  background-color: var(--color-bg-subtle);
}

.article-card__cover-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.article-card__body {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.article-card__title {
  margin: 0;
  font-size: var(--font-size-h3);
  font-weight: 600;
  line-height: var(--line-height-h3);
  color: var(--color-text-primary);
  /* ⚠️ 长标题省略（需求 §8.5 第 2 条） */
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.article-card__summary {
  margin: 0;
  font-size: var(--font-size-caption);
  line-height: var(--line-height-caption);
  color: var(--color-text-secondary);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

@media (max-width: 767px) {
  /* ⚠️ 移动端纵向布局 —— 封面上，文字在下 */
  .article-card {
    flex-direction: column;
  }

  .article-card__cover {
    width: 100%;
  }

  .article-card__title {
    font-size: var(--font-size-body-lg);
    line-height: var(--line-height-body-lg);
    /* ⚠️ 移动端允许换行 —— 两行也读得完 */
    white-space: normal;
  }
}
</style>
