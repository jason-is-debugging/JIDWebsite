import { describe, it, expect } from 'vitest'
import { mount } from '@vue/test-utils'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import MarkdownEditor from '@/components/markdown/MarkdownEditor.vue'
import VisibilityTag from '@/components/common/VisibilityTag.vue'
import ArticleMetaForm from '@/components/admin/ArticleMetaForm.vue'
import CategorySidebar from '@/components/common/CategorySidebar.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { App } from 'vue'

/**
 * 阶段三 UI 稿对齐 —— 视觉与交互契约的回归守卫
 *
 * ## 为什么要钉这些
 *
 * 这些是「看起来对、实际没生效」的坑 —— 单测跑绿了，
 * 页面上的行为却和设计稿不符。
 *
 * | # | 行为 | 不钉住的后果 |
 * | --- | --- | --- |
 * | 1 | **移动端不渲染「并排」** | 点了没区别的误导性 UI |
 * | 2 | **保存状态「有未保存的修改」用 `--color-private-on-light`** | 对比度 2.28:1，关键状态最看不清 |
 * | 3 | **草稿用灰系** | 蓝 = 网盘「继承」，橙 = 私有，两个模块串味 |
 * | 4 | **表单里没有「保存」按钮** | 两个保存入口，用户困惑 |
 * | 5 | **「全部」带计数** | 量级关系不明 |
 * | 6 | **TOC 窄屏断点是 1024px** | 768~1023px 三栏挤爆，正文溢出 |
 */

const globalMountOptions = {
  global: { plugins: [{ install(app: App) { setupElementPlus(app) } }] },
}

/** 读源文件 —— 断点与 token 这类「写在 CSS 里」的行为只能这么验 */
function readSource(relative: string): string {
  const path = fileURLToPath(new URL(relative, import.meta.url))
  return readFileSync(path, 'utf8')
}

/** 一份最小可用的表单模型 */
const FORM_MODEL = {
  title: '标题',
  slug: '',
  summary: '',
  coverNodeId: null,
  coverUrl: null,
  categoryId: null,
  tagIds: [],
  visibility: 'draft' as const,
  isTop: false,
}

describe('MarkdownEditor —— 移动端模式切换', () => {
  it('⚠️ 移动端不渲染「并排」选项', () => {
    const wrapper = mount(MarkdownEditor, {
      props: { modelValue: '', mobile: true },
      ...globalMountOptions,
    })

    const labels = wrapper.findAll('.el-radio-button').map((r) => r.text())
    expect(labels).toContain('只写')
    expect(labels).toContain('只预览')
    // ⚠️ **点了没区别的选项不给** —— 375px 下每半只有 ~187px
    expect(labels).not.toContain('并排')
  })

  it('桌面端渲染全部三个模式', () => {
    const wrapper = mount(MarkdownEditor, {
      props: { modelValue: '', mobile: false },
      ...globalMountOptions,
    })

    const labels = wrapper.findAll('.el-radio-button').map((r) => r.text())
    expect(labels).toEqual(['只写', '只预览', '并排'])
  })

  it('⚠️ 移动端强制只写布局', () => {
    const wrapper = mount(MarkdownEditor, {
      props: { modelValue: '', mobile: true, layout: 'split' },
      ...globalMountOptions,
    })

    // ⚠️ **CSS 会把 split 强制成单列** —— 视觉上等于只写
    expect(wrapper.find('.markdown-editor__panels--write').exists()).toBe(true)
    expect(wrapper.find('.markdown-editor__panels--split').exists()).toBe(false)
  })
})

describe('保存状态的对比度', () => {
  it('⚠️ 「有未保存的修改」用 --color-private-on-light，不用 --color-warning', () => {
    const source = readSource('../views/admin/BlogEditorView.vue')

    // ⚠️ **--color-warning 在白底上只有 2.28:1** —— 不达标
    expect(source).not.toContain('var(--color-warning)')
    // 5.91:1 —— 达标
    expect(source).toContain('--color-private-on-light')
  })

  it('保存条吸顶', () => {
    const source = readSource('../views/admin/BlogEditorView.vue')
    expect(source).toContain('position: sticky')
    expect(source).toContain('--layout-admin-header-height')
  })

  it('保存状态是「图标 + 文字 + 颜色」三重编码', () => {
    const source = readSource('../views/admin/BlogEditorView.vue')
    // ⚠️ **每个状态都要有图标** —— 颜色不是唯一信息
    for (const icon of ['CircleCheck', 'EditPen', 'Loading', 'WarningFilled', 'CircleClose', 'Document']) {
      expect(source).toContain(icon)
    }
    expect(source).toContain('blog-editor__save-state-icon')
  })
})

describe('VisibilityTag —— 草稿用灰系', () => {
  it('草稿是灰底灰字，不是蓝也不是橙', () => {
    const wrapper = mount(VisibilityTag, {
      props: { visibility: 'draft' },
      ...globalMountOptions,
    })

    const html = wrapper.html()
    expect(html).toContain('visibility-tag--draft')
    expect(html).not.toContain('visibility-tag--public')
    expect(html).not.toContain('visibility-tag--private')
  })

  it('⚠️ 三种可见性的图标互不相同 —— 去掉颜色也能区分', () => {
    const render = (visibility: 'public' | 'private' | 'draft'): string => {
      const wrapper = mount(VisibilityTag, { props: { visibility }, ...globalMountOptions })
      const svg = wrapper.find('svg')
      return svg.attributes('viewBox') ?? ''
      // ⚠️ **图标不同 → 渲染出的 path 不同** ——
      //    这是「图标 + 文字 + 颜色」三重编码里图标那一重
    }
    const pathOf = (visibility: 'public' | 'private' | 'draft'): string => {
      const wrapper = mount(VisibilityTag, { props: { visibility }, ...globalMountOptions })
      return wrapper.find('path').attributes('d') ?? ''
    }

    const paths = [
      pathOf('public'),
      pathOf('private'),
      pathOf('draft'),
    ]
    // ⚠️ **三枚图标必须两两不同**
    expect(paths[0]).not.toBe(paths[1])
    expect(paths[0]).not.toBe(paths[2])
    expect(paths[1]).not.toBe(paths[2])
    expect(paths.every((p) => p !== '')).toBe(true)
    expect(render('draft')).not.toBe('')
  })

  it('⚠️ 草稿图标是 EditPen（半铅笔 = 未完成），不是 Share / Document', () => {
    const source = readSource('../components/common/VisibilityTag.vue')
    // ⚠️ **Share 是网盘「继承」的图标** —— 博客里不能出现
    expect(source).toContain("draft: { label: '草稿', icon: 'EditPen'")
    expect(source).not.toContain("icon: 'Share'")
    expect(source).not.toContain("icon: 'Document'")
  })
})

describe('ArticleMetaForm —— 表单内没有保存按钮', () => {
  it('⚠️ 页面顶部保存条已有「保存」—— 表单里不再重复', () => {
    const wrapper = mount(ArticleMetaForm, {
      props: {
        model: FORM_MODEL,
        categories: [],
        tags: [],
      },
      ...globalMountOptions,
    })

    const buttons = wrapper.findAll('button').filter((b) => b.text() === '保存')
    expect(buttons).toHaveLength(0)
  })

  it('可见性选项带图标', () => {
    const wrapper = mount(ArticleMetaForm, {
      props: {
        model: FORM_MODEL,
        categories: [],
        tags: [],
      },
      ...globalMountOptions,
    })

    expect(wrapper.findAll('.article-meta-form__visibility-icon').length).toBe(3)
  })
})

describe('CategorySidebar —— 「全部」带计数', () => {
  const CATEGORY = {
    id: 1,
    name: '技术',
    slug: 'tech',
    description: null,
    sortOrder: 0,
    coverUrl: null,
    coverNodeId: null,
    articleCount: 42,
  }

  it('给了 total 就渲染计数', () => {
    const wrapper = mount(CategorySidebar, {
      props: {
        categories: [CATEGORY],
        activeSlug: null,
        total: 128,
      },
      ...globalMountOptions,
    })

    const firstItem = wrapper.findAll('.category-sidebar__item')[0]
    expect(firstItem.find('.category-sidebar__count').text()).toBe('128')
  })

  it('没给 total 就不渲染计数', () => {
    const wrapper = mount(CategorySidebar, {
      props: {
        categories: [CATEGORY],
        activeSlug: null,
      },
      ...globalMountOptions,
    })

    const firstItem = wrapper.findAll('.category-sidebar__item')[0]
    expect(firstItem.find('.category-sidebar__count').exists()).toBe(false)
  })
})

describe('布局 token', () => {
  it('⚠️ --layout-filter-width 已登记，且值为 240px', () => {
    const tokens = readSource('../styles/tokens.css')
    expect(tokens).toContain('--layout-filter-width: 240px')
  })

  it('访客端窄侧栏用 token，不再写魔法值 240px', () => {
    for (const file of [
      '../views/front/BlogListView.vue',
      '../views/front/BlogSearchView.vue',
      '../views/front/BlogDetailView.vue',
    ]) {
      const source = readSource(file)
      expect(source).toContain('var(--layout-filter-width)')
      // ⚠️ **散落的 240px 是 token 存在的理由**
      expect(source).not.toMatch(/width:\s*240px/)
    }
  })
})

describe('详情页 —— 窄屏目录条', () => {
  it('⚠️ 窄屏断点是 1024px，不是 768px', () => {
    const source = readSource('../views/front/BlogDetailView.vue')
    // ⚠️ **768~1023px 之间三栏放不下** —— 正文会被挤到溢出
    expect(source).toContain('(max-width: 1023px)')
    expect(source).toContain("useMediaQuery('(max-width: 1023px)')")
  })

  it('目录条在正文上方（不是文章末尾）', () => {
    const source = readSource('../views/front/BlogDetailView.vue')
    const tocBarIndex = source.indexOf('blog-detail-view__toc-bar')
    const markdownIndex = source.indexOf('<MarkdownView')
    expect(tocBarIndex).toBeGreaterThan(-1)
    expect(tocBarIndex).toBeLessThan(markdownIndex)
  })

  it('目录条是粘性的', () => {
    const source = readSource('../views/front/BlogDetailView.vue')
    const tocBarBlock = source.slice(
      source.indexOf('.blog-detail-view__toc-bar {'),
      source.indexOf('.blog-detail-view__toc-bar-label'),
    )
    expect(tocBarBlock).toContain('position: sticky')
  })
})

describe('搜索页 —— 与列表页一致', () => {
  it('⚠️ 侧栏收进抽屉（原来常驻）', () => {
    const source = readSource('../views/front/BlogSearchView.vue')
    expect(source).toContain('filterDrawerVisible')
    expect(source).toContain('el-drawer')
  })

  it('⚠️ 排序 / 每页条数复用 BlogListToolbar（不再自己写一套）', () => {
    const source = readSource('../views/front/BlogSearchView.vue')
    expect(source).toContain('BlogListToolbar')
    // ⚠️ **两处逻辑重复，改一处会漏另一处**
    expect(source).not.toContain('blog-search-view__controls')
    expect(source).not.toContain('blog-search-view__size')
  })
})

describe('标签预设色 —— 对比度', () => {
  it('⚠️ .tag-color-danger 的文字色不是 --color-danger（2.9:1 不达标）', () => {
    const source = readSource('../styles/blog.css')
    const block = source.slice(source.indexOf('.tag-color-danger {'))
    const rule = block.slice(0, block.indexOf('}'))
    expect(rule).toContain('--color-text-primary')
    expect(rule).not.toContain('color: var(--color-danger)')
  })
})
