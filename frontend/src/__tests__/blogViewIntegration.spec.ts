import { describe, it, expect, vi, beforeEach } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { nextTick, type App } from 'vue'
import { createRouter, createMemoryHistory } from 'vue-router'
import { createPinia } from 'pinia'
import BlogDetailView from '@/views/front/BlogDetailView.vue'
import BlogEditorView from '@/views/admin/BlogEditorView.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { ArticleDetail } from '@/types/blog'

/**
 * 阶段三 UI 稿 —— 视图级集成测试
 *
 * ## 为什么要有这层
 *
 * 组件单测验证「组件自己渲染对不对」，
 * 但 UI 稿要定的是**「整页拼起来之后长什么样、行为对不对」**：
 *
 * | # | 行为 | 组件单测验不了的原因 |
 * | --- | --- | --- |
 * | 1 | **窄屏时目录条在正文上方、侧栏消失** | 要同时看断点状态与模板分支 |
 * | 2 | **目录条显示「N 节」** | 要先有 `headings`（来自 MarkdownView 的 ready 事件） |
 * | 3 | **移动端编辑器元信息收进折叠条** | 要看 `isMobile` 与模板分支的配合 |
 * | 4 | **保存状态显示图标 + 文字** | 要看 composable 状态 → 视图的映射 |
 *
 * ⚠️ **不调真实接口** —— api 层被 mock 掉，只验证「前端这一侧的渲染与交互」。
 */

/** 当前是否视为窄屏（1023px 以下） */
let compact = false

/** 移动端（767px 以下） */
let mobile = false

/**
 * stub `window.matchMedia`
 *
 * ⚠️ jsdom 没实现 `matchMedia` —— `useMediaQuery` 里那句
 *    `if (!window.matchMedia) return` 就是为此兜底的。
 *    这里自己 stub 一个可控的，让三种断点都能走到。
 */
function stubMatchMedia(): void {
  Object.defineProperty(window, 'matchMedia', {
    writable: true,
    configurable: true,
    value: (query: string): MediaQueryList => {
      const matches = query.includes('max-width: 1023px')
        ? compact
        : query.includes('max-width: 767px')
          ? mobile
          : false
      return {
        matches,
        media: query,
        onchange: null,
        addEventListener: vi.fn(),
        removeEventListener: vi.fn(),
        addListener: vi.fn(),
        removeListener: vi.fn(),
        dispatchEvent: vi.fn(),
      } as unknown as MediaQueryList
    },
  })
}

/** 文章详情样例 */
const DETAIL: ArticleDetail = {
  id: 1,
  title: '测试文章',
  slug: 'test-article',
  summary: '摘要',
  contentMd: '# 一、准备\n\n正文\n\n## 二、执行\n\n正文\n\n## 三、收尾\n\n正文',
  coverUrl: null,
  coverNodeId: null,
  coverExternalUrl: null,
  category: null,
  tags: [],
  visibility: 'public',
  isTop: false,
  viewCount: 10,
  wordCount: 20,
  readingMinutes: 1,
  revision: 1,
  prev: null,
  next: null,
  publishedAt: '2026-11-01T00:00:00Z',
  createdAt: '2026-11-01T00:00:00Z',
  updatedAt: '2026-11-01T00:00:00Z',
}

const getPublicArticle = vi.fn()
const getPublicNeighbors = vi.fn()
const getPublicCategories = vi.fn()
const getPublicTags = vi.fn()
const getAdminArticle = vi.fn()
const createArticle = vi.fn()
const updateArticle = vi.fn()

vi.mock('@/api/blog', () => ({
  getPublicArticle: (...args: unknown[]) => getPublicArticle(...args),
  getPublicNeighbors: (...args: unknown[]) => getPublicNeighbors(...args),
  getPublicCategories: (...args: unknown[]) => getPublicCategories(...args),
  getPublicTags: (...args: unknown[]) => getPublicTags(...args),
  isSafeCoverUrl: () => true,
  resolveCoverUrl: (u: string) => u,
}))

vi.mock('@/api/blogAdmin', () => ({
  getAdminArticle: (...args: unknown[]) => getAdminArticle(...args),
  createArticle: (...args: unknown[]) => createArticle(...args),
  updateArticle: (...args: unknown[]) => updateArticle(...args),
  getAdminCategories: async () => [],
  getAdminTags: async () => [],
}))

vi.mock('@/stores/blogAdmin', () => ({
  useBlogAdminStore: () => ({
    ensureLoaded: async () => {},
    categories: [],
    tags: [],
  }),
}))

/**
 * 造一个内存路由
 *
 * ⚠️ **视图里用了 `useRoute()` / `useRouter()`** ——
 *    没有路由实例时 `route` 是 undefined，直接抛
 *    「Cannot read properties of undefined (reading 'name')」。
 */
function makeRouter(path: string, name: string) {
  return createRouter({
    history: createMemoryHistory(),
    routes: [{ path, name, component: { template: '<div />' } }],
  })
}

/** 挂载选项 —— 含 Element Plus、Pinia 与路由 */
function mountOptions(router: ReturnType<typeof makeRouter>) {
  return {
    global: {
      plugins: [
        { install(app: App) { setupElementPlus(app) } },
        // ⚠️ **Pinia 要装** —— `updateDocumentTitle` 会读站点配置 store
        createPinia(),
        router,
      ],
      stubs: { RouterLink: true },
    },
  }
}

beforeEach(() => {
  compact = false
  mobile = false
  stubMatchMedia()
  getPublicArticle.mockReset().mockResolvedValue(DETAIL)
  getPublicNeighbors.mockReset().mockResolvedValue({ prev: null, next: null })
  getPublicCategories.mockReset().mockResolvedValue({ items: [], total: 0 })
  getPublicTags.mockReset().mockResolvedValue({ items: [] })
  getAdminArticle.mockReset().mockResolvedValue({
    ...DETAIL,
    revision: 1,
    coverWarning: null,
    coverExternalUrl: null,
    tags: [],
  })
  createArticle.mockReset()
  updateArticle.mockReset().mockResolvedValue({ revision: 2, coverWarning: null })
})

/** 挂详情页并等 MarkdownView 吐 headings */
async function mountDetail() {
  const router = makeRouter('/blog/:slug', 'front-blog-detail')
  await router.push('/blog/test-article')
  await router.isReady()

  const wrapper = mount(BlogDetailView, mountOptions(router))
  await flushPromises()
  await nextTick()
  await nextTick()
  return wrapper
}

describe('BlogDetailView —— 窄屏目录条', () => {
  it('⚠️ 宽屏：不渲染行内目录条', async () => {
    const wrapper = await mountDetail()
    expect(wrapper.find('.blog-detail-view__toc-bar').exists()).toBe(false)
  })

  it('⚠️ 窄屏（≤1023px）：渲染行内目录条，且在正文上方', async () => {
    compact = true
    const wrapper = await mountDetail()

    const bar = wrapper.find('.blog-detail-view__toc-bar')
    expect(bar.exists()).toBe(true)

    // ⚠️ **位置必须在正文之前** —— 原来在文章末尾，读者滚到底才看得到
    const html = wrapper.html()
    expect(html.indexOf('blog-detail-view__toc-bar')).toBeLessThan(
      html.indexOf('markdown-body'),
    )
  })

  it('⚠️ 窄屏：侧栏目录消失', async () => {
    compact = true
    const wrapper = await mountDetail()
    expect(wrapper.find('.blog-detail-view__toc').exists()).toBe(false)
  })

  it('⚠️ 宽屏：侧栏目录保留', async () => {
    const wrapper = await mountDetail()
    expect(wrapper.find('.blog-detail-view__toc').exists()).toBe(true)
  })

  it('⚠️ 只有一个标题时不渲染目录条 —— 一个标题的目录是噪声', async () => {
    compact = true
    getPublicArticle.mockResolvedValue({
      ...DETAIL,
      contentMd: '# 只有一个标题\n\n正文',
    })
    const wrapper = await mountDetail()
    expect(wrapper.find('.blog-detail-view__toc-bar').exists()).toBe(false)
  })
})

describe('BlogEditorView —— 移动端文章设置', () => {
  /** 挂编辑器页 */
  async function mountEditor() {
    const router = makeRouter('/admin/articles/new', 'admin-article-new')
    await router.push('/admin/articles/new')
    await router.isReady()

    const wrapper = mount(BlogEditorView, mountOptions(router))
    await flushPromises()
    await nextTick()
    return wrapper
  }

  it('⚠️ 桌面端：元信息在左侧栏，没有折叠条', async () => {
    const wrapper = await mountEditor()

    expect(wrapper.find('.blog-editor__settings').exists()).toBe(false)
    expect(wrapper.find('.blog-editor__meta').exists()).toBe(true)
  })

  it('⚠️ 移动端：元信息收进折叠条，默认折叠', async () => {
    mobile = true
    const wrapper = await mountEditor()

    const settings = wrapper.find('.blog-editor__settings')
    expect(settings.exists()).toBe(true)
    // ⚠️ **默认折叠** —— 移动端的核心任务是「写」
    expect(wrapper.find('.blog-editor__settings-body').exists()).toBe(false)
    // ⚠️ **桌面端的左侧栏不见了**
    expect(wrapper.find('.blog-editor__meta').exists()).toBe(false)
  })

  it('⚠️ 移动端：展开后能看到表单，可见性标记常驻', async () => {
    mobile = true
    const wrapper = await mountEditor()

    // ⚠️ **可见性标记在折叠时也常驻** —— 发布前确认可见性最容易出错
    const toggle = wrapper.find('.blog-editor__settings-toggle')
    expect(toggle.find('.visibility-tag').exists()).toBe(true)

    await toggle.trigger('click')
    await nextTick()

    expect(wrapper.find('.blog-editor__settings-body').exists()).toBe(true)
    expect(wrapper.find('.article-meta-form').exists()).toBe(true)
  })
})
