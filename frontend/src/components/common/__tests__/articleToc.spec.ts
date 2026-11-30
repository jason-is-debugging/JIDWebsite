import { describe, it, expect } from 'vitest'
import { mount } from '@vue/test-utils'
import ArticleToc from '@/components/common/ArticleToc.vue'
import type { HeadingAnchor } from '@/types/markdown'

/**
 * `ArticleToc` —— 侧边目录
 *
 * ## 钉住的行为
 *
 * | # | 行为 | 为什么重要 |
 * | --- | --- | --- |
 * | 1 | **用 `<button>` 不是 `<a>`** | 键盘可达；跳转由页面统一处理 |
 * | 2 | **当前项有 `aria-current`** | 屏幕阅读器能告诉用户"你在这一节" |
 * | 3 | **层级缩进靠 class 不靠内联 style** | 样式统一在 CSS 里，不散落 |
 * | 4 | **标题为空时整个不渲染** | 没有标题就不该占一个侧栏 |
 */

const headings: HeadingAnchor[] = [
  { id: 'h1', text: '一级标题', level: 1 },
  { id: 'h2', text: '二级标题', level: 2 },
  { id: 'h3', text: '三级标题', level: 3 },
  { id: 'h4', text: '四级标题', level: 4 },
]

describe('ArticleToc', () => {
  it('渲染所有标题', () => {
    const wrapper = mount(ArticleToc, {
      props: { headings, activeId: '' },
    })

    const links = wrapper.findAll('.article-toc__link')
    expect(links).toHaveLength(4)
    expect(links[0].text()).toBe('一级标题')
    expect(links[3].text()).toBe('四级标题')
  })

  it('用 nav 语义 + aria-label', () => {
    const wrapper = mount(ArticleToc, {
      props: { headings, activeId: '' },
    })

    const nav = wrapper.find('nav')
    expect(nav.exists()).toBe(true)
    expect(nav.attributes('aria-label')).toBe('目录')
  })

  it('当前项有 aria-current="true"', () => {
    const wrapper = mount(ArticleToc, {
      props: { headings, activeId: 'h2' },
    })

    const links = wrapper.findAll('.article-toc__link')
    expect(links[1].attributes('aria-current')).toBe('true')
    // 非当前项不应该有 aria-current
    expect(links[0].attributes('aria-current')).toBeUndefined()
    expect(links[2].attributes('aria-current')).toBeUndefined()
  })

  it('当前项带 active class', () => {
    const wrapper = mount(ArticleToc, {
      props: { headings, activeId: 'h3' },
    })

    const items = wrapper.findAll('.article-toc__item')
    expect(items[2].classes()).toContain('article-toc__item--active')
    expect(items[0].classes()).not.toContain('article-toc__item--active')
  })

  it('层级通过 class 区分', () => {
    const wrapper = mount(ArticleToc, {
      props: { headings, activeId: '' },
    })

    const items = wrapper.findAll('.article-toc__item')
    expect(items[0].classes()).toContain('article-toc__item--h1')
    expect(items[3].classes()).toContain('article-toc__item--h4')
  })

  it('点击某项 emit navigate 并带上 id', async () => {
    const wrapper = mount(ArticleToc, {
      props: { headings, activeId: '' },
    })

    await wrapper.findAll('.article-toc__link')[2].trigger('click')

    expect(wrapper.emitted('navigate')).toBeTruthy()
    expect(wrapper.emitted('navigate')?.[0]).toEqual(['h3'])
  })

  it('⚠️ 标题为空时整个组件不渲染', () => {
    const wrapper = mount(ArticleToc, {
      props: { headings: [], activeId: '' },
    })

    expect(wrapper.find('nav').exists()).toBe(false)
  })

  it('用 button 而不是 a —— 键盘可达', () => {
    const wrapper = mount(ArticleToc, {
      props: { headings, activeId: '' },
    })

    expect(wrapper.findAll('button.article-toc__link')).toHaveLength(4)
    expect(wrapper.findAll('a').length).toBe(0)
  })
})
