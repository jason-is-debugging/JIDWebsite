import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { getPublicArticles, getPublicCategories, getPublicTags, searchArticles } from '@/api/blog'
import {
  buildBlogQuery,
  isCanonicalQuery,
  parseBlogFilters,
  type BlogFilters,
} from '@/utils/blogFilters'
import type { Article, CategoryBrief, TagBrief } from '@/types/blog'
import type { ArticleSort, TagMatchMode } from '@/types/enums'

/**
 * 博客列表 / 搜索页的筛选状态
 *
 * ## 为什么 URL 是唯一真相源
 *
 * 筛选状态**只住在 URL 里**。本 composable 每次都从 `route.query` 重新解析，
 * 用户操作时**改 URL** 而不是改本地 state。
 *
 * 这样做的三个好处：
 * 1. **不可能不同步** —— 只有一份状态
 * 2. 刷新 / 分享 / 前进后退**全部免费正确**
 * 3. 不需要 store
 */
export function useBlogFilters(options: { mode: 'list' | 'search' } = { mode: 'list' }) {
  const route = useRoute()
  const router = useRouter()

  /** 列表数据 */
  const items = ref<Article[]>([])
  /** 总数 */
  const total = ref(0)
  /** 加载中 */
  const loading = ref(false)
  /** 错误文案 */
  const error = ref('')
  /** 搜索模式（仅 search 模式有值） */
  const searchMode = ref<'fts5' | 'like' | null>(null)

  /** 分类字典 */
  const categories = ref<CategoryBrief[]>([])
  /** 标签云 */
  const tags = ref<TagBrief[]>([])

  /**
   * 当前的筛选状态 —— **从 URL 解析出来的 computed**
   *
   * ⚠️ 不是 ref —— 改筛选时**改 URL**，这个 computed 会自动更新。
   */
  const filters = computed(() => parseBlogFilters(route.query))

  /** 搜索关键词 —— 仅 search 模式 */
  const keyword = computed(() => {
    const raw = route.query.q
    return typeof raw === 'string' ? raw.trim() : ''
  })

  /** 请求序号 —— 丢弃过期响应 */
  let requestSeq = 0

  /** 加载文章列表 */
  async function loadArticles(): Promise<void> {
    const seq = ++requestSeq
    loading.value = true
    error.value = ''

    try {
      if (options.mode === 'search') {
        // ⚠️ 关键词为空时**不发请求** —— 搜索接口不接受空关键词
        if (keyword.value === '') {
          items.value = []
          total.value = 0
          return
        }
        const res = await searchArticles({
          q: keyword.value,
          page: filters.value.page,
          pageSize: filters.value.pageSize,
          category: filters.value.category ?? undefined,
          tags: filters.value.tags,
          tagMode: filters.value.tagMode,
          sort: filters.value.sort,
        })
        if (seq !== requestSeq) return
        items.value = res.items
        total.value = res.pagination.total
        searchMode.value = res.searchMode
      } else {
        const res = await getPublicArticles({
          page: filters.value.page,
          pageSize: filters.value.pageSize,
          category: filters.value.category ?? undefined,
          tags: filters.value.tags,
          tagMode: filters.value.tagMode,
          sort: filters.value.sort,
        })
        if (seq !== requestSeq) return
        items.value = res.items
        total.value = res.pagination.total
      }
    } catch (err) {
      if (seq !== requestSeq) return
      items.value = []
      total.value = 0
      error.value = err instanceof Error ? err.message : '文章列表加载失败'
    } finally {
      if (seq === requestSeq) loading.value = false
    }
  }

  /** 加载分类与标签 */
  async function loadTaxonomies(): Promise<void> {
    const [catRes, tagRes] = await Promise.all([
      getPublicCategories().catch(() => [] as CategoryBrief[]),
      getPublicTags().catch(() => null),
    ])
    categories.value = catRes
    if (tagRes !== null) {
      tags.value = tagRes.items
    }
  }

  /**
   * 应用一组筛选变更 —— **改 URL，不改本地 state**
   *
   * @param patch 要改的字段
   * @param opts.keepPage 是否保留页码。**改筛选条件时传 false**
   * @param opts.base 变更的基准状态。**默认用当前 URL 解析出来的**。
   *
   * ⚠️ **为什么需要 `base`** ——
   *    `router.replace` 是异步的，URL 不会立刻变。
   *    同一个 tick 里连续改两次筛选（比如连点两个标签），
   *    第二次拿到的还是**旧 URL** → 第二次的变更会把第一次的**覆盖掉**。
   *    调用方可以把自己的累积结果作为 `base` 传进来。
   */
  function applyFilters(
    patch: Partial<BlogFilters>,
    opts: { keepPage?: boolean; base?: BlogFilters } = {},
  ): void {
    const next: BlogFilters = { ...(opts.base ?? filters.value), ...patch }
    void router.replace({
      query: buildBlogQuery(next, { keepPage: opts.keepPage ?? false }),
    })
  }

  /** 切分类 —— 单选，点已选中的取消 */
  function selectCategory(slug: string | null): void {
    applyFilters({ category: slug })
  }

  /**
   * 切标签 —— 多选
   *
   * ⚠️ **用「当前 URL + 本地待生效状态」算下一个** ——
   *    连点两个标签时，第二次不能基于旧 URL 算（会丢第一个）。
   *    `pendingTags` 记录还没落到 URL 上的标签变更。
   */
  const pendingTags = ref<string[] | null>(null)

  /** 当前生效的标签列表 —— URL 里的 + 待生效的 */
  const activeTags = computed(() => pendingTags.value ?? filters.value.tags)

  function toggleTag(slug: string): void {
    const current = activeTags.value
    const next = current.includes(slug)
      ? current.filter((t) => t !== slug)
      : [...current, slug]
    // ⚠️ **记下待生效的值** —— 下一次 toggle 基于它算
    pendingTags.value = next
    applyFilters({ tags: next })
  }

  /**
   * 切标签模式 —— **不重置已选标签**
   *
   * ⚠️ 只改 `tagMode`，`tags` 原样保留（需求 F-03 第 4 条）。
   */
  function setTagMode(mode: TagMatchMode): void {
    applyFilters({ tagMode: mode })
  }

  /** 切排序 */
  function setSort(sort: ArticleSort): void {
    applyFilters({ sort })
  }

  /** 切每页条数 */
  function setPageSize(pageSize: number): void {
    applyFilters({ pageSize })
  }

  /** 切页码 —— **页码变更要保留** */
  function setPage(page: number): void {
    applyFilters({ page }, { keepPage: true })
  }

  // URL 变化 → 重新加载
  watch(
    () => route.query,
    () => {
      // ⚠️ **URL 里的标签跟上了 → 清掉待生效状态** ——
      //    否则用户点了标签、URL 更新后，`activeTags` 还用着旧的 pending 值，
      //    再点一次会算错。
      if (pendingTags.value !== null) {
        const urlTags = filters.value.tags
        const pending = pendingTags.value
        if (
          pending.length === urlTags.length &&
          pending.every((t) => urlTags.includes(t))
        ) {
          pendingTags.value = null
        }
      }

      void loadArticles()
      // ⚠️ **非法参数 → 改写 URL**（需求 §3.4.4）
      //    用 replace 不是 push，不产生新的历史记录
      if (!isCanonicalQuery(route.query, filters.value)) {
        void router.replace({ query: buildBlogQuery(filters.value, { keepPage: true }) })
      }
    },
    { immediate: true },
  )

  // 首次加载字典
  void loadTaxonomies()

  return {
    filters,
    keyword,
    items,
    total,
    loading,
    error,
    searchMode,
    categories,
    tags,
    /**
     * 当前生效的标签列表
     *
     * ⚠️ **组件要用这个，不是 `filters.tags`** ——
     *    URL 更新是异步的，URL 追上之前 `filters.tags` 还是旧的。
     */
    activeTags,
    loadArticles,
    applyFilters,
    selectCategory,
    toggleTag,
    setTagMode,
    setSort,
    setPageSize,
    setPage,
  }}
