<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import ArticleCard from '@/components/common/ArticleCard.vue'
import CategorySidebar from '@/components/common/CategorySidebar.vue'
import TagCloud from '@/components/common/TagCloud.vue'
import StateBlock from '@/components/common/StateBlock.vue'
import BlogListToolbar from '@/components/front/BlogListToolbar.vue'
import { useBlogFilters } from '@/composables/useBlogFilters'
import { useMediaQuery } from '@/composables/useMediaQuery'

/**
 * 访客博客搜索页
 *
 * ⚠️ **不带 `q` 参数时重定向到列表页**（需求 F-14 第 4 条）——
 *    搜索接口不接受空关键词。
 *
 * ⚠️ **搜索结果的高亮在 `ArticleCard` 里做** —— 组件自己算高亮 HTML。
 *
 * ⚠️ **侧栏收进抽屉，与列表页一致** —— 同一个筛选器在两个页面上
 *    不该有两种形态（UI 稿 §十 P6）。
 *
 * ⚠️ **排序 / 每页条数复用 `BlogListToolbar`** —— 原来这里自己写了一套
 *    radio + 下拉，与列表页重复，改一处会漏另一处（UI 稿 §十 P12）。
 */

const router = useRouter()

const {
  filters,
  keyword,
  items,
  total,
  loading,
  error,
  searchMode,
  categories,
  tags,
  activeTags,
  loadArticles,
  selectCategory,
  toggleTag,
  setTagMode,
  setSort,
  setPageSize,
  setPage,
} = useBlogFilters({ mode: 'search' })

/** 搜索框的本地值 —— 输入时不立刻改 URL，失焦或回车才提交 */
const inputValue = ref(keyword.value)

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

/**
 * 提交搜索
 *
 * ⚠️ **改 URL 而不是改本地 state** —— URL 是唯一真相源。
 *    改筛选条件时页码重置为 1。
 */
function submitSearch(): void {
  const q = inputValue.value.trim()
  if (q === '') {
    void router.replace({ name: 'front-blog' })
    return
  }
  void router.replace({
    name: 'front-blog-search',
    query: { q, ...buildRestQuery() },
  })
}

/** 除 `q` 之外的筛选参数 —— 提交搜索时不能丢掉 */
function buildRestQuery(): Record<string, string> {
  const rest: Record<string, string> = {}
  if (filters.value.category !== null) rest.cat = filters.value.category
  if (filters.value.tags.length > 0) rest.tag = filters.value.tags.join(',')
  if (filters.value.tags.length > 0 && filters.value.tagMode !== 'and') {
    rest.mode = filters.value.tagMode
  }
  if (filters.value.sort !== 'latest') rest.sort = filters.value.sort
  if (filters.value.pageSize !== 20) rest.size = String(filters.value.pageSize)
  return rest
}

onMounted(() => {
  // ⚠️ **不带 q 参数 → 重定向到列表页**
  if (keyword.value === '') {
    void router.replace({ name: 'front-blog' })
  }
})
</script>

<template>
  <div class="blog-search-view">
    <header class="blog-search-view__header">
      <h1 class="blog-search-view__title">搜索</h1>

      <!-- 搜索框 —— 独立一行，页面顶部 -->
      <div class="blog-search-view__box">
        <el-input
          v-model="inputValue"
          placeholder="搜索文章…"
          clearable
          class="blog-search-view__input"
          @keyup.enter="submitSearch"
          @clear="submitSearch"
        >
          <template #prefix>
            <el-icon><Search /></el-icon>
          </template>
        </el-input>
        <el-button type="primary" @click="submitSearch">搜索</el-button>
      </div>

      <!--
        ⚠️ **模糊匹配模式提示** —— FTS5 不可用时的降级模式
        ⚠️ **不据此改渲染逻辑** —— 两种模式的结果集必须一致
      -->
      <el-alert
        v-if="searchMode === 'like'"
        type="info"
        :closable="false"
        show-icon
        title="当前为模糊匹配模式"
        description="全文索引不可用，结果可能不如精确搜索准确。"
      />

      <!-- ⚠️ 移动端筛选按钮 —— 与列表页一致 -->
      <el-button
        v-if="isMobile"
        class="blog-search-view__filter-btn"
        @click="filterDrawerVisible = true"
      >
        筛选
      </el-button>
    </header>

    <div class="blog-search-view__body">
      <!-- 左：筛选侧栏（窄屏收进抽屉） -->
      <aside v-if="!isMobile" class="blog-search-view__side">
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

      <main class="blog-search-view__main">
        <!-- ⚠️ **复用列表页工具栏** —— 排序与每页条数两处逻辑不许重复 -->
        <BlogListToolbar
          :sort="filters.sort"
          :size="filters.pageSize"
          @update:sort="setSort"
          @update:size="setPageSize"
        >
          <template #left>
            <span class="blog-search-view__summary">
              「{{ keyword }}」共 {{ total }} 个结果
            </span>
          </template>
        </BlogListToolbar>

        <StateBlock
          :status="listState"
          :message="error"
          empty-title="没有找到匹配的文章"
          @retry="loadArticles"
        >
          <template #empty>
            <el-button v-if="filters.tagMode === 'and' && filters.tags.length > 0" @click="setTagMode('or')">
              改用「任一包含」看看
            </el-button>
          </template>
        </StateBlock>

        <ul v-if="listState === 'ready'" class="blog-search-view__items">
          <li v-for="article in items" :key="article.id">
            <RouterLink
              :to="{ name: 'front-blog-detail', params: { slug: article.slug } }"
              class="blog-search-view__item-link"
            >
              <!-- ⚠️ **命中词高亮** —— 由 ArticleCard 内部处理 -->
              <ArticleCard
                :article="article"
                :keyword="keyword"
                @filter-category="(slug) => router.push({ name: 'front-blog', query: { cat: slug } })"
                @filter-tag="(slug) => router.push({ name: 'front-blog', query: { tag: slug } })"
              />
            </RouterLink>
          </li>
        </ul>

        <div v-if="total > filters.pageSize" class="blog-search-view__pagination">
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

    <!-- 移动端筛选抽屉 —— 与列表页同一套 -->
    <el-drawer
      v-if="isMobile"
      v-model="filterDrawerVisible"
      title="筛选"
      direction="ltr"
      size="100%"
    >
      <div class="blog-search-view__drawer">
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
.blog-search-view {
  max-width: var(--layout-content-max);
  margin: 0 auto;
  padding: var(--space-6) var(--space-5) var(--space-8);
}

.blog-search-view__header {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  margin-bottom: var(--space-5);
}

.blog-search-view__title {
  margin: 0;
  font-size: var(--font-size-h1);
  line-height: var(--line-height-h1);
  color: var(--color-text-primary);
}

.blog-search-view__box {
  display: flex;
  gap: var(--space-2);
}

.blog-search-view__input {
  max-width: 480px;
}

.blog-search-view__body {
  display: flex;
  gap: var(--space-6);
  align-items: flex-start;
}

.blog-search-view__side {
  flex-shrink: 0;
  width: var(--layout-filter-width);
  display: flex;
  flex-direction: column;
  gap: var(--space-5);
  /* ⚠️ **粘性** —— 与列表页一致 */
  position: sticky;
  top: calc(var(--layout-header-height) + var(--space-4));
}

.blog-search-view__main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.blog-search-view__summary {
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.blog-search-view__items {
  margin: 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.blog-search-view__item-link {
  display: block;
  color: inherit;
  text-decoration: none;
  border-radius: var(--radius-md);
}

.blog-search-view__item-link:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

.blog-search-view__pagination {
  display: flex;
  justify-content: center;
  padding: var(--space-4) 0;
}

.blog-search-view__drawer {
  display: flex;
  flex-direction: column;
  gap: var(--space-5);
}

@media (max-width: 1279px) {
  .blog-search-view__side {
    width: 200px;
  }
}

@media (max-width: 767px) {
  .blog-search-view {
    padding: var(--space-4) var(--space-4) var(--space-6);
  }

  .blog-search-view__body {
    flex-direction: column;
    gap: var(--space-4);
  }

  .blog-search-view__side {
    width: 100%;
    position: static;
  }

  /* ⚠️ **移动端搜索框通栏** —— 480px 会溢出 */
  .blog-search-view__box {
    flex-direction: column;
  }

  .blog-search-view__input {
    max-width: none;
  }
}
</style>
