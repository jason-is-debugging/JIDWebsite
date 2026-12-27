<script setup lang="ts">
import ArticleCard from '@/components/common/ArticleCard.vue'
import type { Article } from '@/types/blog'

/**
 * 首页「最新博客」聚合区块（H-01）
 *
 * ⚠️ 条数由后台站点配置决定，由页面下传，组件不再截断。
 * ⚠️ 只渲染服务端返回的公开文章，前端不做可见性过滤。
 */

withDefaults(
  defineProps<{
    items: Article[]
    loading?: boolean
    errorMessage?: string | null
  }>(),
  { loading: false, errorMessage: null },
)

const emit = defineEmits<{
  retry: []
}>()
</script>

<template>
  <div class="home-blog">
    <div v-if="loading" class="home-blog__skeleton">
      <span v-for="row in 3" :key="row" class="home-blog__skeleton-row" />
    </div>

    <div v-else-if="errorMessage" class="home-blog__state">
      <p class="home-blog__error">{{ errorMessage }}</p>
      <el-button size="small" @click="emit('retry')">重试</el-button>
    </div>

    <p v-else-if="items.length === 0" class="home-blog__empty">还没有发布文章</p>

    <ul v-else class="home-blog__list">
      <li v-for="article in items" :key="article.id" class="home-blog__item">
        <RouterLink :to="{ name: 'front-blog-detail', params: { slug: article.slug } }" class="home-blog__link">
          <ArticleCard :article="article" />
        </RouterLink>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.home-blog__list {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(320px, 1fr));
  gap: var(--space-4);
}

.home-blog__link {
  display: block;
  color: inherit;
}

.home-blog__empty,
.home-blog__state {
  padding: var(--space-6) var(--space-4);
  text-align: center;
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.home-blog__state {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-3);
}

.home-blog__error {
  color: var(--color-danger);
}

.home-blog__skeleton {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.home-blog__skeleton-row {
  display: block;
  height: 88px;
  border-radius: var(--radius-md);
  background-color: var(--color-bg-subtle);
  animation: home-blog-shimmer 1.2s linear infinite;
}

@keyframes home-blog-shimmer {
  0% { opacity: 1; }
  50% { opacity: 0.55; }
  100% { opacity: 1; }
}

@media (max-width: 767px) {
  .home-blog__list {
    grid-template-columns: 1fr;
  }
}
</style>
