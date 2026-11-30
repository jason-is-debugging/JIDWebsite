import { describe, it, expect, vi, beforeEach } from 'vitest'
import { nextTick } from 'vue'
import { useBlogFilters } from '@/composables/useBlogFilters'

/**
 * `useBlogFilters` —— 筛选状态与 URL 的同步
 *
 * ## 为什么这是最该测的一块
 *
 * 需求 §3.4 的核心约束：**筛选状态以 URL 为唯一真相源**。
 * 这条约束一旦破，页面会出现「刷新就丢筛选」「前进后退不回退」这类 bug。
 *
 * ## 钉住的行为
 *
 * | # | 行为 |
 * | --- | --- |
 * | 1 | **改筛选 = 改 URL**，本地不另存一份状态 |
 * | 2 | **改筛选重置页码**（页码变了筛选结果可能没那么多页） |
 * | 3 | **非法 URL 参数 → 改写成规范形式**（用 replace，不堆历史） |
 * | 4 | **切换标签模式不重置已选标签** |
 * | 5 | **切页码保留其它筛选** |
 */

const getPublicArticles = vi.fn()
const searchArticles = vi.fn()
const getPublicCategories = vi.fn()
const getPublicTags = vi.fn()

vi.mock('@/api/blog', () => ({
  getPublicArticles: (...args: unknown[]) => getPublicArticles(...args),
  searchArticles: (...args: unknown[]) => searchArticles(...args),
  getPublicCategories: (...args: unknown[]) => getPublicCategories(...args),
  getPublicTags: (...args: unknown[]) => getPublicTags(...args),
}))

/**
 * ⚠️ **`vue-router` 必须用 `vi.mock` 整体顶掉** ——
 * ESM 的模块命名空间**不可配置**，`vi.spyOn(routerModule, 'useRoute')`
 * 会抛 "Cannot redefine property"。
 */

/** 可变的 query —— 模拟 URL */
let mockQuery: Record<string, string> = {}
/** replace 的调用记录 */
const replaceMock = vi.fn((to: { query?: Record<string, string> }) => {
  if (to.query !== undefined) mockQuery = { ...to.query }
})

vi.mock('vue-router', () => ({
  useRoute: () => ({
    get query() {
      return mockQuery
    },
  }),
  useRouter: () => ({
    replace: replaceMock,
  }),
}))

/** 挂载 composable */
async function mountFilters(
  initialQuery: Record<string, string> = {},
  options: { mode: 'list' | 'search' } = { mode: 'list' },
) {
  mockQuery = { ...initialQuery }
  const composable = useBlogFilters(options)
  await nextTick()
  return { composable }
}

/** 最后一次 replace 的 query */
function lastQuery(): Record<string, string> | undefined {
  const call = replaceMock.mock.calls.at(-1)
  return call?.[0].query as Record<string, string> | undefined
}

beforeEach(() => {
  vi.clearAllMocks()
  mockQuery = {}
  getPublicArticles.mockResolvedValue({
    items: [],
    pagination: { page: 1, pageSize: 20, total: 0, totalPages: 0 },
  })
  searchArticles.mockResolvedValue({
    items: [],
    pagination: { page: 1, pageSize: 20, total: 0, totalPages: 0 },
    searchMode: 'fts5',
    keyword: '',
  })
  getPublicCategories.mockResolvedValue([])
  getPublicTags.mockResolvedValue({ items: [], total: 0 })
})

describe('useBlogFilters —— 从 URL 解析', () => {
  it('空 URL → 默认筛选', async () => {
    const { composable } = await mountFilters()

    expect(composable.filters.value).toEqual({
      category: null,
      tags: [],
      tagMode: 'and',
      sort: 'latest',
      page: 1,
      pageSize: 20,
    })
  })

  it('URL 里的参数被解析出来', async () => {
    const { composable } = await mountFilters({
      cat: 'tech',
      tag: 'rust,vue',
      mode: 'or',
      sort: 'hot',
      page: '3',
      size: '50',
    })

    expect(composable.filters.value.category).toBe('tech')
    expect(composable.filters.value.tags).toEqual(['rust', 'vue'])
    expect(composable.filters.value.tagMode).toBe('or')
    expect(composable.filters.value.sort).toBe('hot')
    expect(composable.filters.value.page).toBe(3)
    expect(composable.filters.value.pageSize).toBe(50)
  })
})

describe('useBlogFilters —— 改筛选就是改 URL', () => {
  it('选分类 → URL 里出现 cat', async () => {
    const { composable } = await mountFilters()

    composable.selectCategory('tech')
    await nextTick()

    expect(replaceMock).toHaveBeenCalledWith({ query: { cat: 'tech' } })
  })

  it('⚠️ 改筛选时页码重置为 1', async () => {
    const { composable } = await mountFilters({ page: '5' })

    composable.selectCategory('tech')
    await nextTick()

    // ⚠️ **page 不该出现在新 URL 里** —— 页码重置了
    expect(lastQuery()?.page).toBeUndefined()
    expect(lastQuery()?.cat).toBe('tech')
  })

  it('⚠️ 切页码时保留其它筛选', async () => {
    const { composable } = await mountFilters({ cat: 'tech', tag: 'rust' })

    composable.setPage(3)
    await nextTick()

    expect(lastQuery()?.page).toBe('3')
    expect(lastQuery()?.cat).toBe('tech')
    expect(lastQuery()?.tag).toBe('rust')
  })

  it('切标签 → 增删对应 slug', async () => {
    const { composable } = await mountFilters()

    composable.toggleTag('rust')
    await nextTick()
    expect(lastQuery()?.tag).toBe('rust')

    composable.toggleTag('vue')
    await nextTick()
    expect(lastQuery()?.tag).toBe('rust,vue')

    // 再点一次 rust → 移除
    composable.toggleTag('rust')
    await nextTick()
    expect(lastQuery()?.tag).toBe('vue')
  })

  it('⚠️ 切标签模式不重置已选标签', async () => {
    const { composable } = await mountFilters({ tag: 'rust,vue' })

    composable.setTagMode('or')
    await nextTick()

    // ⚠️ **tag 必须还在** —— 只改模式
    expect(lastQuery()?.tag).toBe('rust,vue')
    expect(lastQuery()?.mode).toBe('or')
  })

  it('切排序 → URL 里出现 sort', async () => {
    const { composable } = await mountFilters()

    composable.setSort('hot')
    await nextTick()

    expect(lastQuery()?.sort).toBe('hot')
  })
})

describe('useBlogFilters —— 非法参数改写', () => {
  it('⚠️ URL 里的非法 sort → 改写成规范形式', async () => {
    await mountFilters({ sort: 'nonsense' })

    await nextTick()
    await nextTick()

    // ⚠️ **非法值被清掉了**（默认值不写进 URL）
    expect(lastQuery()?.sort).toBeUndefined()
  })

  it('⚠️ 不带 tag 却带 mode → 改写', async () => {
    await mountFilters({ mode: 'or' })

    await nextTick()
    await nextTick()

    expect(lastQuery()?.mode).toBeUndefined()
  })
})

describe('useBlogFilters —— 数据加载', () => {
  it('列表模式调 getPublicArticles', async () => {
    await mountFilters({ cat: 'tech' })

    expect(getPublicArticles).toHaveBeenCalledWith(
      expect.objectContaining({ category: 'tech' }),
    )
  })

  it('⚠️ 搜索模式关键词为空 → 不发请求', async () => {
    await mountFilters({}, { mode: 'search' })

    expect(searchArticles).not.toHaveBeenCalled()
  })

  it('搜索模式有关键词 → 调 searchArticles', async () => {
    await mountFilters({ q: 'rust' }, { mode: 'search' })

    expect(searchArticles).toHaveBeenCalledWith(expect.objectContaining({ q: 'rust' }))
  })

  it('标签数组原样传给 api 层（拼接在 api 层做）', async () => {
    await mountFilters({ tag: 'rust,vue' })

    expect(getPublicArticles).toHaveBeenCalledWith(
      expect.objectContaining({ tags: ['rust', 'vue'] }),
    )
  })
})
