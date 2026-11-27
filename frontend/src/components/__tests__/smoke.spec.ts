import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { h } from 'vue'
import MarkdownView from '@/components/markdown/MarkdownView.vue'
import StateBlock from '@/components/common/StateBlock.vue'
import HeroBar from '@/components/layout/HeroBar.vue'
import NotFoundView from '@/views/front/NotFoundView.vue'
import type { PublicSiteConfig } from '@/types/siteConfig'

/**
 * 组件挂载冒烟测试
 *
 * 目的是抓运行时错误（模板编译错误、undefined 访问、图标未注册等），
 * 这类问题 vue-tsc 和 vite build 都发现不了
 */

/** Element Plus 图标在测试里不注册，用桩组件替代 */
const globalStubs = {
  'el-icon': { template: '<span class="el-icon-stub"><slot /></span>' },
  'el-empty': { template: '<div class="el-empty-stub"><slot /></div>' },
  'el-result': { template: '<div class="el-result-stub"><slot name="extra" /></div>' },
  'el-button': { template: '<button><slot /></button>' },
  'el-alert': { template: '<div class="el-alert-stub"><slot /></div>' },
  'el-tag': { template: '<span class="el-tag-stub"><slot /></span>' },
  'el-switch': { template: '<span class="el-switch-stub" />' },
  'el-input': { template: '<input class="el-input-stub" />' },
  'el-form-item': { template: '<div class="el-form-item-stub"><slot /></div>' },
  'el-upload': { template: '<div class="el-upload-stub"><slot /></div>' },
  'el-radio-group': { template: '<div><slot /></div>' },
  'el-radio-button': { template: '<span><slot /></span>' },
  'el-table': { template: '<div><slot /></div>' },
  'el-table-column': { template: '<div><slot /></div>' },
  'el-drawer': { template: '<div><slot /></div>' },
  'el-divider': { template: '<hr />' },
}

/** 站点配置样例 */
const config: PublicSiteConfig = {
  version: 1,
  status: 'published',
  publishedAt: '2026-11-20T08:00:00Z',
  updatedAt: '2026-11-20T08:00:00Z',
  siteName: "JID's Space",
  logoUrl: null,
  avatarUrl: null,
  slogan: '测试 Slogan',
  seoDescription: '描述',
  footerCopyright: null,
  icpNumber: null,
  aboutMd: '# 关于\n\n正文',
  email: 'jid@example.com',
  socialLinks: [],
  home: { showBlog: true, showDrive: true, blogCount: 5, driveCount: 5 },
}

describe('MarkdownView', () => {
  it('渲染 Markdown 内容', async () => {
    const wrapper = mount(MarkdownView, {
      props: { source: '# 标题\n\n正文内容' },
      global: { stubs: globalStubs },
    })
    // 渲染发生在 onMounted 后，等一次 tick 让 DOM 更新
    await wrapper.vm.$nextTick()
    expect(wrapper.html()).toContain('标题')
    expect(wrapper.html()).toContain('正文内容')
  })

  it('源码变化后重新渲染', async () => {
    const wrapper = mount(MarkdownView, {
      props: { source: '第一版' },
      global: { stubs: globalStubs },
    })
    await wrapper.setProps({ source: '第二版' })
    expect(wrapper.html()).toContain('第二版')
  })

  it('ready 事件回传标题锚点', () => {
    const wrapper = mount(MarkdownView, {
      props: { source: '# 一\n\n## 二' },
      global: { stubs: globalStubs },
    })
    const emitted = wrapper.emitted('ready')
    expect(emitted).toBeTruthy()
    const headings = emitted?.[0]?.[0] as { id: string }[]
    expect(headings).toHaveLength(2)
    expect(headings[0].id).toBe('一')
  })

  it('loading 态显示骨架而非内容', () => {
    const wrapper = mount(MarkdownView, {
      props: { source: '# 不应出现', loading: true },
      global: { stubs: globalStubs },
    })
    expect(wrapper.html()).not.toContain('不应出现')
  })
})

describe('StateBlock', () => {
  it('loading 态渲染骨架', () => {
    const wrapper = mount(StateBlock, {
      props: { status: 'loading' },
      global: { stubs: globalStubs },
    })
    expect(wrapper.find('.state-block__skeleton').exists()).toBe(true)
  })

  it('empty 态渲染空状态', () => {
    const wrapper = mount(StateBlock, {
      props: { status: 'empty', emptyTitle: '还没有内容' },
      global: { stubs: globalStubs },
    })
    expect(wrapper.find('.state-block__panel').exists()).toBe(true)
  })

  it('error 态渲染错误面板', () => {
    const wrapper = mount(StateBlock, {
      props: { status: 'error', message: '加载失败' },
      global: { stubs: globalStubs },
    })
    expect(wrapper.find('.state-block__panel').exists()).toBe(true)
  })

  it('有数据时渲染 slot 内容', () => {
    const wrapper = mount(StateBlock, {
      props: { status: 'ready' },
      slots: { default: () => h('p', { class: 'real-content' }, '有内容') },
      global: { stubs: globalStubs },
    })
    expect(wrapper.find('.real-content').exists()).toBe(true)
  })
})

describe('HeroBar', () => {
  it('展示站点名与 Slogan', () => {
    const wrapper = mount(HeroBar, {
      props: { config },
      global: { stubs: globalStubs },
    })
    expect(wrapper.html()).toContain('JID')
    expect(wrapper.html()).toContain('测试 Slogan')
  })

  it('config 为 null 时不报错', () => {
    const wrapper = mount(HeroBar, {
      props: { config: null },
      global: { stubs: globalStubs },
    })
    expect(wrapper.html()).toContain('我的站点')
  })
})

describe('NotFoundView', () => {
  it('渲染 404 页面', () => {
    const wrapper = mount(NotFoundView, {
      global: {
        stubs: {
          ...globalStubs,
          RouterLink: { template: '<a><slot /></a>' },
        },
      },
    })
    expect(wrapper.html()).toContain('404')
  })
})
