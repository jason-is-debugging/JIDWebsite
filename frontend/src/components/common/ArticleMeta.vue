<script setup lang="ts">
import { computed } from 'vue'
import { formatDate } from '@/utils/format'
import type { Article } from '@/types/blog'

/**
 * 文章元信息行 —— 发布时间 / 阅读量 / 阅读时长 / 分类 / 标签
 *
 * ⚠️ **分类与标签是可点击的筛选入口** —— 但组件**不自己改筛选**，
 *    只 emit 出去由页面决定（页面才知道 URL 怎么写）。
 *
 * ⚠️ **访客端不出现可见性标签** —— 访客看到的文章必然是公开的
 *    （设计基调 T-04），标了也是废话。
 */

const props = withDefaults(
  defineProps<{
    /** 文章 */
    article: Article
    /** 阅读时长。列表页没有这个字段（列表接口不下发） */
    readingMinutes?: number | null
    /** 是否显示标签 */
    showTags?: boolean
  }>(),
  {
    readingMinutes: null,
    showTags: true,
  },
)

const emit = defineEmits<{
  /** 点击分类 */
  'filter-category': [slug: string]
  /** 点击标签 */
  'filter-tag': [slug: string]
}>()

/** 发布时间文案 */
const publishedText = computed(() => {
  if (props.article.publishedAt === null) return '未发布'
  return formatDate(props.article.publishedAt)
})
</script>

<template>
  <div class="article-meta">
    <span v-if="article.publishedAt !== null" class="article-meta__item">
      <el-icon><Calendar /></el-icon>
      <span>{{ publishedText }}</span>
    </span>

    <span class="article-meta__item">
      <el-icon><View /></el-icon>
      <span>{{ article.viewCount }} 阅读</span>
    </span>

    <!-- ⚠️ 阅读时长由服务端算，前端只显示 -->
    <span v-if="readingMinutes !== null" class="article-meta__item">
      <el-icon><Timer /></el-icon>
      <span>{{ readingMinutes }} 分钟阅读</span>
    </span>

    <button
      v-if="article.categorySlug !== null"
      type="button"
      class="article-meta__item article-meta__link"
      @click="emit('filter-category', article.categorySlug)"
    >
      <el-icon><Folder /></el-icon>
      <span>{{ article.categoryName }}</span>
    </button>

    <!--
      标签是可点击的筛选入口。
      ⚠️ 用 <button> 而不是 <span> —— 键盘可达。
    -->
    <span v-if="showTags && article.tags.length > 0" class="article-meta__tags">
      <button
        v-for="tag in article.tags"
        :key="tag.id"
        type="button"
        class="article-meta__tag"
        @click="emit('filter-tag', tag.slug)"
      >
        #{{ tag.name }}
      </button>
    </span>
  </div>
</template>

<style scoped>
.article-meta {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  flex-wrap: wrap;
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.article-meta__item {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
}

/* 可点击项 —— 保留焦点环，键盘用户能看到焦点 */
.article-meta__link {
  padding: 0;
  border: none;
  background: none;
  color: var(--color-text-secondary);
  font-size: inherit;
  cursor: pointer;
  transition: color var(--duration-fast) var(--ease-standard);
}

.article-meta__link:hover {
  color: var(--color-primary);
}

.article-meta__link:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
  border-radius: var(--radius-sm);
}

.article-meta__tags {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.article-meta__tag {
  padding: 0;
  border: none;
  background: none;
  color: var(--color-text-secondary);
  font-size: inherit;
  cursor: pointer;
  transition: color var(--duration-fast) var(--ease-standard);
}

.article-meta__tag:hover {
  color: var(--color-primary);
}

.article-meta__tag:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
  border-radius: var(--radius-sm);
}
</style>
