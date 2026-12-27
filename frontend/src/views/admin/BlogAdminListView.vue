<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import ArticleAdminTable, { type ArticleRowAction } from '@/components/admin/ArticleAdminTable.vue'
import ArticleBatchDialog from '@/components/admin/ArticleBatchDialog.vue'
import ArticleUploadDialog from '@/components/admin/ArticleUploadDialog.vue'
import { getAdminArticles, batchArticles, deleteArticle, changeArticleVisibility, setArticleTop, resetArticleViewCount } from '@/api/blogAdmin'
import { useBlogAdminStore } from '@/stores/blogAdmin'
import type { Article, BatchArticleRequest } from '@/types/blog'
import type { ArticleAdminSort, Visibility } from '@/types/enums'

/**
 * 后台文章列表页
 *
 * 编排：筛选栏 + 表格 + 批量操作 + 快捷操作。
 *
 * ⚠️ **筛选状态在 URL 里** —— 与前台一致，URL 是唯一真相源。
 */

const route = useRoute()
const router = useRouter()
const blogAdminStore = useBlogAdminStore()

/** 列表数据 */
const items = ref<Article[]>([])
/** 总数 */
const total = ref(0)
/** 可见性角标 */
const counts = ref<{ all: number; public: number; private: number; draft: number } | null>(null)
/** 加载中 */
const loading = ref(false)
/** 错误文案 */
const errorMessage = ref('')

/** 已选文章 id */
const selectedIds = ref<number[]>([])

/** 从文件发布抽屉 */
const uploadVisible = ref(false)

/** 批量对话框 */
const batchVisible = ref(false)
const batchSubmitting = ref(false)

/** 可见性流转对话框 */
const visibilityVisible = ref(false)
const visibilityTarget = ref<Article | null>(null)
const visibilityValue = ref<Visibility>('public')

/* ---------------- URL 状态 ---------------- */

/** 关键词 —— 立即反映到 URL */
const keyword = ref(typeof route.query.kw === 'string' ? route.query.kw : '')
/** 可见性筛选 */
const visibilityFilter = ref<string>(
  typeof route.query.vis === 'string' ? route.query.vis : 'all',
)
/** 分类筛选（id） */
const categoryFilter = ref<number | null>(
  typeof route.query.cid === 'string' ? Number.parseInt(route.query.cid, 10) : null,
)
/** 排序 */
const sort = ref<ArticleAdminSort>(
  typeof route.query.sort === 'string' &&
    (route.query.sort === 'updated_at' ||
      route.query.sort === 'published_at' ||
      route.query.sort === 'view_count')
    ? route.query.sort
    : 'updated_at',
)
/** 页码 */
const page = ref(typeof route.query.page === 'string' ? Number.parseInt(route.query.page, 10) : 1)

/** 草稿开关 —— URL 里 `draft=1` 表示开 */
const includeDraft = ref(route.query.draft === '1')

/** 把筛选状态写回 URL */
function syncUrl(): void {
  const query: Record<string, string> = {}
  if (keyword.value.trim() !== '') query.kw = keyword.value.trim()
  if (visibilityFilter.value !== 'all') query.vis = visibilityFilter.value
  if (categoryFilter.value !== null) query.cid = String(categoryFilter.value)
  if (sort.value !== 'updated_at') query.sort = sort.value
  if (page.value > 1) query.page = String(page.value)
  if (includeDraft.value) query.draft = '1'
  void router.replace({ query })
}

/** 加载列表 */
async function loadList(): Promise<void> {
  loading.value = true
  errorMessage.value = ''
  try {
    const res = await getAdminArticles({
      page: page.value,
      pageSize: 20,
      includeDraft: includeDraft.value,
      visibility: visibilityFilter.value as Visibility | 'all',
      keyword: keyword.value.trim() === '' ? undefined : keyword.value.trim(),
      categoryId: categoryFilter.value ?? undefined,
      sort: sort.value,
    })
    items.value = res.items
    total.value = res.pagination.total
    counts.value = res.counts
    selectedIds.value = []

    // ⚠️ **筛选了草稿但开关关着 → 自动打开并提示**（契约 §1.2）
    //    管理员选了「草稿」筛选器却看不到结果，会以为是 bug
    if (visibilityFilter.value === 'draft' && !includeDraft.value) {
      includeDraft.value = true
      ElMessage.info('已自动打开「显示草稿」开关')
      syncUrl()
    }

    // ⚠️ **分类已不存在 → 清掉筛选并提示**（模块设计 §6.7.3）
    if (total.value === 0 && categoryFilter.value !== null) {
      const exists = blogAdminStore.categories.some((c) => c.id === categoryFilter.value)
      if (blogAdminStore.loaded && !exists) {
        categoryFilter.value = null
        ElMessage.warning('分类已不存在，筛选条件已重置')
        syncUrl()
      }
    }
  } catch (err) {
    items.value = []
    total.value = 0
    errorMessage.value = err instanceof Error ? err.message : '文章列表加载失败'
  } finally {
    loading.value = false
  }
}

/** 改筛选 → 页码重置为 1 */
function applyFilterChange(): void {
  page.value = 1
  syncUrl()
  void loadList()
}

/* ---------------- 操作 ---------------- */

/** 行内操作 */
async function handleAction(article: Article, action: ArticleRowAction): Promise<void> {
  switch (action) {
    case 'edit': {
      void router.push({ name: 'admin-article-edit', params: { id: String(article.id) } })
      return
    }
    case 'visibility': {
      visibilityTarget.value = article
      visibilityValue.value = article.visibility
      visibilityVisible.value = true
      return
    }
    case 'top': {
      await setArticleTop(article.id, { isTop: !article.isTop })
      ElMessage.success(article.isTop ? '已取消置顶' : '已置顶')
      await loadList()
      return
    }
    case 'reset-views': {
      const res = await resetArticleViewCount(article.id)
      ElMessage.success(`已将 ${res.previousCount} 次阅读清零`)
      await loadList()
      return
    }
    case 'delete': {
      await ElMessageBox.confirm(
        `确定删除「${article.title}」吗？该操作不可撤销。`,
        '删除文章',
        { type: 'warning', confirmButtonText: '删除', cancelButtonText: '取消' },
      )
      await deleteArticle(article.id)
      ElMessage.success('文章已删除')
      await loadList()
      return
    }
  }
}

/** 可见性流转 */
async function handleVisibilitySubmit(): Promise<void> {
  if (visibilityTarget.value === null) return
  const res = await changeArticleVisibility(visibilityTarget.value.id, {
    visibility: visibilityValue.value,
  })
  visibilityVisible.value = false

  // ⚠️ **从公开退回草稿 / 私有 → 老链接也访问不到了**，要提示
  if (res.visibility !== 'public') {
    ElMessage.warning(`已改为「${res.visibility === 'private' ? '私有' : '草稿'}」，访客将无法再访问`)
  } else {
    ElMessage.success('可见性已更新')
  }
  await loadList()
}

/** 批量操作 */
async function handleBatchSubmit(payload: BatchArticleRequest): Promise<void> {
  batchSubmitting.value = true
  try {
    const res = await batchArticles(payload)
    batchVisible.value = false

    // ⚠️ **部分失败要明确告知** —— 失败的条目不在 succeeded 里
    if (res.missingIds.length > 0) {
      ElMessage.warning(
        `已处理 ${res.affected} 篇，${res.missingIds.length} 篇不存在（${res.missingIds.join('、')}）`,
      )
    } else {
      ElMessage.success(`已处理 ${res.affected} 篇文章`)
    }
    await loadList()
  } finally {
    batchSubmitting.value = false
  }
}

onMounted(async () => {
  await blogAdminStore.ensureLoaded()
  await loadList()
})

// URL 变化（浏览器前进后退）→ 重新加载
watch(
  () => route.query,
  async (query) => {
    const nextPage = typeof query.page === 'string' ? Number.parseInt(query.page, 10) : 1
    const nextKeyword = typeof query.kw === 'string' ? query.kw : ''
    if (
      nextPage !== page.value ||
      nextKeyword !== keyword.value ||
      (query.draft === '1') !== includeDraft.value
    ) {
      page.value = Number.isInteger(nextPage) && nextPage > 0 ? nextPage : 1
      keyword.value = nextKeyword
      includeDraft.value = query.draft === '1'
      await loadList()
    }
  },
)
</script>

<template>
  <div class="blog-admin-list">
    <header class="blog-admin-list__header">
      <h1 class="blog-admin-list__title">博客管理</h1>
      <div class="blog-admin-list__actions">
        <el-button @click="uploadVisible = true">从文件发布</el-button>
        <el-button type="primary" @click="router.push({ name: 'admin-article-new' })">
          新建文章
        </el-button>
      </div>
    </header>

    <!-- 筛选栏 -->
    <div class="blog-admin-list__filters">
      <el-input
        v-model="keyword"
        placeholder="搜索标题 / 摘要 / 正文"
        clearable
        class="blog-admin-list__keyword"
        @change="applyFilterChange"
      />

      <el-select
        v-model="visibilityFilter"
        placeholder="可见性"
        class="blog-admin-list__filter"
        @change="applyFilterChange"
      >
        <el-option value="all" label="全部可见性" />
        <el-option value="public" label="公开" />
        <el-option value="private" label="私有" />
        <el-option value="draft" label="草稿" />
      </el-select>

      <el-select
        v-model="categoryFilter"
        placeholder="全部分类"
        clearable
        class="blog-admin-list__filter"
        @change="applyFilterChange"
      >
        <el-option
          v-for="c in blogAdminStore.categories"
          :key="c.id"
          :value="c.id"
          :label="c.name"
        />
      </el-select>

      <el-select
        v-model="sort"
        class="blog-admin-list__filter"
        @change="applyFilterChange"
      >
        <el-option value="updated_at" label="最近修改" />
        <el-option value="published_at" label="发布时间" />
        <el-option value="view_count" label="阅读量" />
      </el-select>

      <!-- ⚠️ 草稿开关 -->
      <div class="blog-admin-list__draft">
        <span class="blog-admin-list__draft-label">显示草稿</span>
        <el-switch v-model="includeDraft" @change="applyFilterChange" />
      </div>
    </div>

    <!-- 批量操作条 -->
    <div v-if="selectedIds.length > 0" class="blog-admin-list__batch">
      <span class="blog-admin-list__selected">已选 {{ selectedIds.length }} 项</span>
      <el-button size="small" @click="batchVisible = true">批量操作</el-button>
      <el-button size="small" @click="selectedIds = []">取消选择</el-button>
    </div>

    <!-- 表格 -->
    <ArticleAdminTable
      :items="items"
      :selected-ids="selectedIds"
      :loading="loading"
      :counts="counts"
      @selection-change="selectedIds = $event"
      @action="handleAction"
    />

    <!-- 分页 -->
    <div v-if="total > 20" class="blog-admin-list__pagination">
      <el-pagination
        :current-page="page"
        :page-size="20"
        :total="total"
        layout="prev, pager, next"
        background
        @current-change="
          (p: number) => {
            page = p
            syncUrl()
            loadList()
          }
        "
      />
    </div>

    <!-- 从文件发布 -->
    <ArticleUploadDialog
      v-model="uploadVisible"
      :categories="blogAdminStore.categories"
      :tags="blogAdminStore.tags"
      @committed="loadList"
    />

    <!-- 批量操作对话框 -->
    <ArticleBatchDialog
      v-model="batchVisible"
      :count="selectedIds.length"
      :article-ids="selectedIds"
      :categories="blogAdminStore.categories"
      :tags="blogAdminStore.tags"
      :submitting="batchSubmitting"
      @submit="handleBatchSubmit"
    />

    <!-- 可见性流转对话框 -->
    <el-dialog v-model="visibilityVisible" title="修改可见性" width="400px">
      <p v-if="visibilityTarget !== null" class="blog-admin-list__dialog-title">
        {{ visibilityTarget.title }}
      </p>
      <el-radio-group v-model="visibilityValue">
        <el-radio value="public">公开</el-radio>
        <el-radio value="private">私有</el-radio>
        <el-radio value="draft">草稿</el-radio>
      </el-radio-group>
      <template #footer>
        <el-button @click="visibilityVisible = false">取消</el-button>
        <el-button type="primary" @click="handleVisibilitySubmit">确定</el-button>
      </template>
    </el-dialog>
  </div>
</template>

<style scoped>
.blog-admin-list {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  padding: var(--space-5) var(--space-6) var(--space-8);
}

.blog-admin-list__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.blog-admin-list__title {
  margin: 0;
  font-size: var(--font-size-h2);
  line-height: var(--line-height-h2);
  color: var(--color-text-primary);
}

.blog-admin-list__actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.blog-admin-list__filters {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  flex-wrap: wrap;
}

.blog-admin-list__keyword {
  width: 260px;
}

.blog-admin-list__filter {
  width: 150px;
}

.blog-admin-list__draft {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.blog-admin-list__draft-label {
  font-size: var(--font-size-caption);
  color: var(--color-text-regular);
}

.blog-admin-list__batch {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-sm);
  background-color: var(--color-primary-light-9);
}

.blog-admin-list__selected {
  font-size: var(--font-size-caption);
  color: var(--color-primary);
}

.blog-admin-list__pagination {
  display: flex;
  justify-content: center;
  padding: var(--space-3) 0;
}

.blog-admin-list__dialog-title {
  margin: 0 0 var(--space-3);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

@media (max-width: 767px) {
  .blog-admin-list {
    padding: var(--space-4) var(--space-4) var(--space-6);
  }

  .blog-admin-list__keyword,
  .blog-admin-list__filter {
    width: 100%;
  }

  /* ⚠️ **筛选栏在移动端不吸顶** —— 吸顶会占掉 1/3 屏，
     正文（表格/卡片）才是要滚动的内容 */
  .blog-admin-list__filters {
    position: static;
  }
}
</style>
