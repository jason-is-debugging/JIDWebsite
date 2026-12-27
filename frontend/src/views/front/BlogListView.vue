<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'
import ArticleCard from '@/components/common/ArticleCard.vue'
import CategorySidebar from '@/components/common/CategorySidebar.vue'
import TagCloud from '@/components/common/TagCloud.vue'
import StateBlock from '@/components/common/StateBlock.vue'
import BlogListToolbar from '@/components/front/BlogListToolbar.vue'
import { useBlogFilters } from '@/composables/useBlogFilters'
import { useMediaQuery } from '@/composables/useMediaQuery'

/**
 * 访客博客列表页
 *
 * 编排：筛选栏（分类侧栏 + 标签云）+ 工具栏 + 文章列表 + 分页。
 *
 * ⚠️ **筛选状态在 URL 里** —— 本页不存任何筛选 state，
 *    全部由 `useBlogFilters` 从 `route.query` 解析出来。
 */

const router = useRouter()

const {
  filters,
  activeTags,
  items,
  total,
  loading,
  error,
  categories,
  tags,
  loadArticles,
  selectCategory,
  toggleTag,
  setTagMode,
  setSort,
  setPageSize,
  setPage,
} = useBlogFilters({ mode: 'list' })

/** 移动端判定 —— <768px */
const isMobile = useMediaQuery('(max-width: 767px)')

/** 移动端筛选抽屉 */
const filterDrawerVisible = ref(false)

/** 三态 */
const listState = computed<'loading' | 'empty' | 'error' | 'ready'>(() => {
  if (loading.value && items.value.length === 0) return 'loading'
  if (error.value !== '') return 'error'
  if (items.value.length === 0) return 'empty'
  return 'ready'
})

/** 从卡片里的分类 / 标签跳转 —— 跳回列表页并带上筛选 */
function filterByCategory(slug: string): void {
  void router.push({ name: 'front-blog', query: { cat: slug } })
}

function filterByTag(slug: string): void {
  void router.push({ name: 'front-blog', query: { tag: slug } })
}
</script>

<template>
  <div class="blog-list-view">
    <header class="blog-list-view__header">
      <h1 class="blog-list-view__title">博客</h1>

      <!-- ⚠️ 移动端把侧栏收进抽屉 —— 顶部一个按钮 -->
      <el-button
        v-if="isMobile"
        class="blog-list-view__filter-btn"
        @click="filterDrawerVisible = true"
      >
        筛选
      </el-button>
    </header>

    <div class="blog-list-view__body">
      <!-- 左：筛选侧栏 -->
      <aside v-if="!isMobile" class="blog-list-view__side">
        <CategorySidebar
          :categories="categories"
          :active-slug="filters.category"
          :total="total"
          @select="selectCategory"
        />

        <TagCloud
          :tags="tags"
          :selected="activeTags"
          :mode="filters.tagMode"
          @toggle="toggleTag"
          @update:mode="setTagMode"
        />
      </aside>

      <!-- 右：列表 -->
      <main class="blog-list-view__main">
        <BlogListToolbar
          :sort="filters.sort"
          :size="filters.pageSize"
          :total="total"
          @update:sort="setSort"
          @update:size="setPageSize"
        />

        <StateBlock
          :status="listState"
          :message="error"
          :empty-title="filters.tags.length > 0 ? '没有符合条件的文章' : '还没有公开的文章'"
          @retry="loadArticles"
        >
          <template #empty>
            <!--
              ⚠️ **AND 模式且无结果** → 给「改用『任一包含』看看」的按钮
              ⚠️ **只在 AND 模式下给** —— OR 模式还无结果就是真的没有
            -->
            <el-button
              v-if="filters.tagMode === 'and' && filters.tags.length > 0"
              @click="setTagMode('or')"
            >
              改用「任一包含」看看
            </el-button>
          </template>
        </StateBlock>

        <!--
          ⚠️ 列表用 <ul> / <li> —— 不是 <div> 堆叠（设计基调 §8.7）
          ⚠️ 整卡是链接 —— 触控目标天然够大
        -->
        <ul v-if="listState === 'ready'" class="blog-list-view__items">
          <li v-for="article in items" :key="article.id">
            <RouterLink
              :to="{ name: 'front-blog-detail', params: { slug: article.slug } }"
              class="blog-list-view__item-link"
            >
              <ArticleCard
                :article="article"
                @filter-category="filterByCategory"
                @filter-tag="filterByTag"
              />
            </RouterLink>
          </li>
        </ul>

        <!-- 分页 -->
        <div v-if="total > filters.pageSize" class="blog-list-view__pagination">
          <el-pagination
            :current-page="filters.page"
            :page-size="filters.pageSize"
            :total="total"
            layout="prev, pager, next"
            background
            @current-change="setPage"
          />
        </div>
      </main>
    </div>

    <!-- 移动端筛选抽屉 -->
    <el-drawer
      v-if="isMobile"
      v-model="filterDrawerVisible"
      title="筛选"
      direction="ltr"
      size="100%"
    >
      <div class="blog-list-view__drawer">
        <CategorySidebar
          :categories="categories"
          :active-slug="filters.category"
          :total="total"
          @select="selectCategory"
        />

        <TagCloud
          :tags="tags"
          :selected="activeTags"
          :mode="filters.tagMode"
          @toggle="toggleTag"
          @update:mode="setTagMode"
        />
      </div>
    </el-drawer>
  </div>
</template>

<style scoped>
.blog-list-view {
  max-width: var(--layout-content-max);
  margin: 0 auto;
  padding: var(--space-6) var(--space-5) var(--space-8);
}

.blog-list-view__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  margin-bottom: var(--space-5);
}

.blog-list-view__title {
  margin: 0;
  font-size: var(--font-size-h1);
  line-height: var(--line-height-h1);
  color: var(--color-text-primary);
}

.blog-list-view__body {
  display: flex;
  gap: var(--space-6);
  align-items: flex-start;
}

.blog-list-view__side {
  flex-shrink: 0;
  width: var(--layout-filter-width);
  display: flex;
  flex-direction: column;
  gap: var(--space-5);
  position: sticky;
  top: calc(var(--layout-header-height) + var(--space-4));
}

.blog-list-view__main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.blog-list-view__items {
  margin: 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

/* 整卡是链接 */
.blog-list-view__item-link {
  display: block;
  color: inherit;
  text-decoration: none;
  border-radius: var(--radius-md);
}

.blog-list-view__item-link:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

.blog-list-view__pagination {
  display: flex;
  justify-content: center;
  padding: var(--space-4) 0;
}

.blog-list-view__drawer {
  display: flex;
  flex-direction: column;
  gap: var(--space-5);
}

@media (max-width: 1279px) {
  .blog-list-view__side {
    width: 200px;
  }
}

@media (max-width: 767px) {
  .blog-list-view {
    padding: var(--space-4) var(--space-4) var(--space-6);
  }

  /* ⚠️ 移动端侧栏收进抽屉 —— 单列显示 */
  .blog-list-view__body {
    flex-direction: column;
    gap: var(--space-4);
  }

  .blog-list-view__side {
    width: 100%;
    position: static;
  }
}
</style>
