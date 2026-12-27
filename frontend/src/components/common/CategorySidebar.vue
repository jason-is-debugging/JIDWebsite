<script setup lang="ts">
import type { CategoryBrief } from '@/types/blog'

/**
 * 分类侧栏 —— 名称 + 公开文章数
 *
 * ⚠️ **categories 为空时整个侧栏不渲染**（需求 F-15 第 2 条）——
 *    没有分类时留一个空侧栏只会占地方。
 *
 * ⚠️ **用 `<nav>` + `<button>`** —— 语义上是导航，且键盘可达。
 */

withDefaults(
  defineProps<{
    /** 分类列表 */
    categories: CategoryBrief[]
    /** 当前选中的分类 slug */
    activeSlug: string | null
    /**
     * 「全部」的计数 —— 当前结果总数
     *
     * ⚠️ **补上它才有量级关系** —— 「全部 128 / 技术 42 / 随笔 31」
     *    一目了然；没有它就只剩「全部」两个字，读者无法判断规模。
     */
    total?: number | null
    /** 加载中 */
    loading?: boolean
  }>(),
  {
    total: null,
    loading: false,
  },
)

const emit = defineEmits<{
  /** 选中某个分类。`null` = 取消分类筛选 */
  select: [slug: string | null]
}>()
</script>

<template>
  <!-- ⚠️ 空列表不渲染侧栏 -->
  <nav v-if="categories.length > 0" class="category-sidebar" aria-label="分类筛选">
    <h2 class="category-sidebar__title">分类</h2>

    <ul class="category-sidebar__list">
      <li>
        <button
          type="button"
          class="category-sidebar__item"
          :class="{ 'category-sidebar__item--active': activeSlug === null }"
          :aria-current="activeSlug === null ? 'true' : undefined"
          @click="emit('select', null)"
        >
          <span class="category-sidebar__name">全部</span>
          <span v-if="total !== null" class="category-sidebar__count">{{ total }}</span>
        </button>
      </li>
      <li v-for="category in categories" :key="category.id">
        <button
          type="button"
          class="category-sidebar__item"
          :class="{ 'category-sidebar__item--active': activeSlug === category.slug }"
          :aria-current="activeSlug === category.slug ? 'true' : undefined"
          @click="emit('select', category.slug)"
        >
          <span class="category-sidebar__name">{{ category.name }}</span>
          <span class="category-sidebar__count">{{ category.articleCount }}</span>
        </button>
      </li>
    </ul>
  </nav>
</template>

<style scoped>
.category-sidebar {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.category-sidebar__title {
  margin: 0;
  font-size: var(--font-size-caption);
  font-weight: 600;
  color: var(--color-text-secondary);
}

.category-sidebar__list {
  margin: 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.category-sidebar__item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  width: 100%;
  min-height: 32px;
  padding: 0 var(--space-3);
  border: none;
  border-radius: var(--radius-sm);
  background: none;
  color: var(--color-text-regular);
  font-size: var(--font-size-caption);
  text-align: left;
  cursor: pointer;
  transition:
    background-color var(--duration-fast) var(--ease-standard),
    color var(--duration-fast) var(--ease-standard);
}

.category-sidebar__item:hover {
  background-color: var(--color-bg-subtle);
  color: var(--color-text-primary);
}

.category-sidebar__item:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

/*
 * 选中态 —— **不只靠背景色**：文字加粗 + 主色 + 左侧竖条（三重区分）。
 */
.category-sidebar__item--active {
  background-color: var(--color-primary-light-9);
  color: var(--color-primary);
  font-weight: 600;
  box-shadow: inset 2px 0 0 var(--color-primary);
}

.category-sidebar__name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.category-sidebar__count {
  flex-shrink: 0;
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.category-sidebar__item--active .category-sidebar__count {
  color: var(--color-primary);
}

@media (max-width: 767px) {
  .category-sidebar__item {
    /* ⚠️ 移动端触控目标 ≥44px */
    min-height: 44px;
  }
}
</style>
