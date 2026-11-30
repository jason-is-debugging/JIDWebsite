import { describe, it, expect, beforeEach } from 'vitest'
import { mount } from '@vue/test-utils'
import { type App } from 'vue'
import ArticleCard from '@/components/common/ArticleCard.vue'
import TagCloud from '@/components/common/TagCloud.vue'
import CategorySidebar from '@/components/common/CategorySidebar.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { Article } from '@/types/blog'

/**
 * 访客博客的三个公共组件
 *
 * ## 钉住的行为
 *
 * | 组件 | 行为 | 为什么重要 |
 * | --- | --- | --- |
 * | `ArticleCard` | **无封面时不渲染 `<img>`** | 判据是 `coverUrl` 而不是 `coverNodeId` —— 后者是可能悬空的引用 |
 * | `ArticleCard` | **搜索高亮只允许 `<mark>`** | `v-html` 的唯一入口，XSS 防线在这 |
 * | `TagCloud` | **多选 + AND/OR 模式组** | 需求 F-03 第 4 条：切模式不重置已选标签 |
 * | `CategorySidebar` | **空列表时整个侧栏不渲染** | 没有分类时不留空占位 |
 */

const globalMountOptions = {
  global: { plugins: [{ install(app: App) { setupElementPlus(app) } }] },
}

/** 造一篇文章 */
function makeArticle(overrides: Partial<Article> = {}): Article {
  return {
    id: 1,
    title: '测试文章',
    slug: 'test-article',
    summary: '这是摘要',
    coverUrl: null,
    coverNodeId: null,
    categoryId: null,
    categoryName: null,
    categorySlug: null,
    tags: [],
    visibility: 'public',
    isTop: false,
    viewCount: 10,
    publishedAt: '2026-01-01T00:00:00Z',
    createdAt: '2026-01-01T00:00:00Z',
    updatedAt: '2026-01-01T00:00:00Z',
    ...overrides,
  }
}

beforeEach(() => {
  document.body.innerHTML = ''
})

describe('ArticleCard —— 封面', () => {
  it('⚠️ 无封面时不渲染 img —— 不留空白块', () => {
    const wrapper = mount(ArticleCard, {
      props: { article: makeArticle() },
      ...globalMountOptions,
    })

    expect(wrapper.find('.article-card__cover').exists()).toBe(false)
    expect(wrapper.find('img').exists()).toBe(false)
  })

  it('有封面时渲染 img，src 补上 baseURL', () => {
    const wrapper = mount(ArticleCard, {
      props: { article: makeArticle({ coverUrl: '/api/drive/files/7/content' }) },
      ...globalMountOptions,
    })

    const img = wrapper.find('.article-card__cover-img')
    expect(img.exists()).toBe(true)
    // ⚠️ **不能变成 /api/api/...** —— 后端返回的路径已含 /api 前缀
    expect(img.attributes('src')).not.toContain('/api/api/')
  })

  it('⚠️ coverNodeId 有值但 coverUrl 为空 → 仍不渲染封面', () => {
    // ⚠️ **coverNodeId 可能是悬空引用** —— 节点被删了但引用还在
    const wrapper = mount(ArticleCard, {
      props: { article: makeArticle({ coverNodeId: 99 }) },
      ...globalMountOptions,
    })

    expect(wrapper.find('.article-card__cover').exists()).toBe(false)
  })

  it('外部封面地址不是 http/https → 不渲染', () => {
    const wrapper = mount(ArticleCard, {
      props: { article: makeArticle({ coverUrl: 'javascript:alert(1)' }) },
      ...globalMountOptions,
    })

    expect(wrapper.find('img').exists()).toBe(false)
  })
})

describe('ArticleCard —— 搜索高亮', () => {
  it('有关键词时标题包 <mark>', () => {
    const wrapper = mount(ArticleCard, {
      props: { article: makeArticle({ title: 'Rust 入门' }), keyword: 'rust' },
      ...globalMountOptions,
    })

    // ⚠️ **只看渲染出来的 mark 元素** —— 模板里的注释也含 "<mark>" 字样
    expect(wrapper.find('.article-card__title mark').exists()).toBe(true)
    expect(wrapper.find('.article-card__title mark').text()).toBe('Rust')
  })

  it('无关键词时用普通文本插值', () => {
    const wrapper = mount(ArticleCard, {
      props: { article: makeArticle({ title: 'Rust 入门' }), keyword: '' },
      ...globalMountOptions,
    })

    expect(wrapper.find('.article-card__title mark').exists()).toBe(false)
    expect(wrapper.find('.article-card__title').text()).toBe('Rust 入门')
  })

  it('⚠️ 标题里的 script 被转义 —— 只有 mark 是真实标签', () => {
    const wrapper = mount(ArticleCard, {
      props: {
        article: makeArticle({ title: '<script>alert(1)</script>' }),
        keyword: 'script',
      },
      ...globalMountOptions,
    })

    expect(wrapper.find('.article-card__title script').exists()).toBe(false)
  })
})

describe('ArticleCard —— 分类与标签', () => {
  it('⚠️ 分类与标签是筛选入口 —— 只 emit，不自己改 URL', async () => {
    const wrapper = mount(ArticleCard, {
      props: {
        article: makeArticle({
          categoryId: 1,
          categoryName: '技术',
          categorySlug: 'tech',
          tags: [{ id: 5, name: 'Rust', slug: 'rust', color: 'primary', articleCount: 3 }],
        }),
      },
      ...globalMountOptions,
    })

    await wrapper.find('.article-meta__link').trigger('click')
    expect(wrapper.emitted('filter-category')?.[0]).toEqual(['tech'])

    await wrapper.find('.article-meta__tag').trigger('click')
    expect(wrapper.emitted('filter-tag')?.[0]).toEqual(['rust'])
  })
})

describe('TagCloud —— 多选与模式', () => {
  const tags = [
    { id: 1, name: 'Rust', slug: 'rust', color: 'primary' as const, articleCount: 3 },
    { id: 2, name: 'Vue', slug: 'vue', color: 'success' as const, articleCount: 2 },
  ]

  it('点标签 emit toggle 并带上 slug', async () => {
    const wrapper = mount(TagCloud, {
      props: { tags, selected: [], mode: 'and' },
      ...globalMountOptions,
    })

    await wrapper.findAll('.tag-cloud__tag')[0]!.trigger('click')
    expect(wrapper.emitted('toggle')?.[0]).toEqual(['rust'])
  })

  it('⚠️ 已选中的标签有 aria-pressed', () => {
    const wrapper = mount(TagCloud, {
      props: { tags, selected: ['rust'], mode: 'and' },
      ...globalMountOptions,
    })

    const buttons = wrapper.findAll('.tag-cloud__tag')
    expect(buttons[0]!.attributes('aria-pressed')).toBe('true')
    expect(buttons[1]!.attributes('aria-pressed')).toBe('false')
  })

  it('渲染 AND/OR 模式组，文案是「同时包含 / 任一包含」', () => {
    const wrapper = mount(TagCloud, {
      props: { tags, selected: [], mode: 'and' },
      ...globalMountOptions,
    })

    expect(wrapper.text()).toContain('同时包含')
    expect(wrapper.text()).toContain('任一包含')
  })

  it('⚠️ readonly 时不渲染模式组', () => {
    const wrapper = mount(TagCloud, {
      props: { tags, selected: [], mode: 'and', readonly: true },
      ...globalMountOptions,
    })

    expect(wrapper.find('.tag-cloud__mode').exists()).toBe(false)
    expect(wrapper.text()).not.toContain('同时包含')
  })

  it('⚠️ 标签为空时整个区域不显示', () => {
    const wrapper = mount(TagCloud, {
      props: { tags: [], selected: [], mode: 'and' },
      ...globalMountOptions,
    })

    expect(wrapper.find('.tag-cloud__list').exists()).toBe(false)
  })
})

describe('CategorySidebar', () => {
  const categories = [
    {
      id: 1,
      name: '技术',
      slug: 'tech',
      description: null,
      sortOrder: 0,
      coverUrl: null,
      coverNodeId: null,
      articleCount: 3,
    },
  ]

  it('⚠️ 空列表时整个侧栏不渲染', () => {
    const wrapper = mount(CategorySidebar, {
      props: { categories: [], activeSlug: null },
      ...globalMountOptions,
    })

    expect(wrapper.find('nav').exists()).toBe(false)
  })

  it('渲染「全部」入口与分类项', () => {
    const wrapper = mount(CategorySidebar, {
      props: { categories, activeSlug: null },
      ...globalMountOptions,
    })

    expect(wrapper.findAll('.category-sidebar__item')).toHaveLength(2)
    expect(wrapper.text()).toContain('全部')
    expect(wrapper.text()).toContain('技术')
  })

  it('点分类 emit select 带上 slug', async () => {
    const wrapper = mount(CategorySidebar, {
      props: { categories, activeSlug: null },
      ...globalMountOptions,
    })

    await wrapper.findAll('.category-sidebar__item')[1]!.trigger('click')
    expect(wrapper.emitted('select')?.[0]).toEqual(['tech'])
  })

  it('点「全部」emit null', async () => {
    const wrapper = mount(CategorySidebar, {
      props: { categories, activeSlug: 'tech' },
      ...globalMountOptions,
    })

    await wrapper.findAll('.category-sidebar__item')[0]!.trigger('click')
    expect(wrapper.emitted('select')?.[0]).toEqual([null])
  })

  it('当前分类有 aria-current', () => {
    const wrapper = mount(CategorySidebar, {
      props: { categories, activeSlug: 'tech' },
      ...globalMountOptions,
    })

    const items = wrapper.findAll('.category-sidebar__item')
    expect(items[1]!.attributes('aria-current')).toBe('true')
    expect(items[0]!.attributes('aria-current')).toBeUndefined()
  })
})
