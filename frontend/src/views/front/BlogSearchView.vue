<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import ArticleCard from '@/components/common/ArticleCard.vue'
import CategorySidebar from '@/components/common/CategorySidebar.vue'
import TagCloud from '@/components/common/TagCloud.vue'
import StateBlock from '@/components/common/StateBlock.vue'
import { useBlogFilters } from '@/composables/useBlogFilters'

/**
 * 访客博客搜索页
 *
 * ⚠️ **不带 `q` 参数时重定向到列表页**（需求 F-14 第 4 条）——
 *    搜索接口不接受空关键词。
 *
 * ⚠️ **搜索结果的高亮在 `ArticleCard` 里做** —— 组件自己算高亮 HTML。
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

      <!-- 搜索框 -->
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
    </header>

    <div class="blog-search-view__body">
      <aside class="blog-search-view__side">
        <CategorySidebar
          :categories="categories"
          :active-slug="filters.category"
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
        <div class="blog-search-view__toolbar">
          <span class="blog-search-view__summary">
            「{{ keyword }}」共 {{ total }} 个结果
          </span>

          <div class="blog-search-view__controls">
            <el-radio-group
              :model-value="filters.sort"
              size="small"
              @update:model-value="
                (v: string | number | boolean | undefined) => {
                  if (v === 'latest' || v === 'oldest' || v === 'hot') setSort(v)
                }
              "
            >
              <el-radio-button value="latest">最新发布</el-radio-button>
              <el-radio-button value="oldest">最早发布</el-radio-button>
              <el-radio-button value="hot">最热</el-radio-button>
            </el-radio-group>

            <el-select
              :model-value="filters.pageSize"
              size="small"
              class="blog-search-view__size"
              @update:model-value="
                (v: string | number | boolean | undefined) => setPageSize(Number(v))
              "
            >
              <el-option :value="10" label="每页 10 条" />
              <el-option :value="20" label="每页 20 条" />
              <el-option :value="50" label="每页 50 条" />
            </el-select>
          </div>
        </div>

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
  width: 240px;
  display: flex;
  flex-direction: column;
  gap: var(--space-5);
}

.blog-search-view__main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.blog-search-view__toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  flex-wrap: wrap;
}

.blog-search-view__summary {
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.blog-search-view__controls {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  flex-wrap: wrap;
}

.blog-search-view__size {
  width: 110px;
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
  }
}
</style>
