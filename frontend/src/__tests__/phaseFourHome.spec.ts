import { beforeEach, describe, expect, it, vi } from 'vitest'
import { mount, flushPromises, type VueWrapper } from '@vue/test-utils'
import { createPinia, setActivePinia } from 'pinia'
import { createMemoryHistory, createRouter, type Router } from 'vue-router'
import type { App } from 'vue'
import HomeView from '@/views/front/HomeView.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import { useSiteConfigStore } from '@/stores/siteConfig'
import type { Article } from '@/types/blog'
import type { PublicDriveNode } from '@/types/drive'

vi.mock('@/api/phaseFour', () => ({
  getHomeLatestArticles: vi.fn(),
  getHomeLatestFiles: vi.fn(),
}))

import { getHomeLatestArticles, getHomeLatestFiles } from '@/api/phaseFour'

const mockArticles = vi.mocked(getHomeLatestArticles)
const mockFiles = vi.mocked(getHomeLatestFiles)

/** 构造首页测试用的最小路由表 */
function makeRouter(): Router {
  return createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/', name: 'front-home-index', component: { template: '<div />' } },
      { path: '/blog', name: 'front-blog', component: { template: '<div />' } },
      { path: '/blog/:slug', name: 'front-blog-detail', component: { template: '<div />' } },
      { path: '/drive', name: 'front-drive', component: { template: '<div />' } },
      { path: '/admin/setup', name: 'admin-setup', component: { template: '<div />' } },
    ],
  })
}

const article: Article = {
  id: 1,
  title: '最新文章标题',
  slug: 'latest-post',
  summary: '摘要',
  visibility: 'public',
  isTop: false,
  viewCount: 3,
  publishedAt: '2026-01-01T00:00:00Z',
  createdAt: '2026-01-01T00:00:00Z',
  updatedAt: '2026-01-01T00:00:00Z',
  category: null,
  tags: [],
  coverUrl: null,
  coverNodeId: null,
}

const file: PublicDriveNode = {
  id: 10,
  parentId: 1,
  name: 'public.md',
  kind: 'file',
  size: 12,
  mime: 'text/markdown',
  createdAt: '2026-01-02T00:00:00Z',
  updatedAt: '2026-01-02T00:00:00Z',
}

/** 把配置写进「本次挂载用的 pinia」—— pinia 的 store 实例绑定在注入的实例上 */
function seedConfig(pinia: ReturnType<typeof createPinia>, showDrive = true): void {
  const store = useSiteConfigStore(pinia)
  store.$state.loaded = true
  store.$state.notPublished = false
  store.$state.config = {
    version: 1,
    status: 'published',
    publishedAt: '2026-01-01T00:00:00Z',
    updatedAt: '2026-01-01T00:00:00Z',
    siteName: '测试站点',
    logoUrl: null,
    avatarUrl: null,
    slogan: '个人站点',
    seoDescription: null,
    footerCopyright: null,
    icpNumber: null,
    aboutMd: null,
    email: null,
    socialLinks: [],
    home: { showBlog: true, showDrive, blogCount: 6, driveCount: 8 },
  }
}

async function mountHome(showDrive = true): Promise<{ wrapper: VueWrapper; router: Router }> {
  const router = makeRouter()
  await router.push('/')
  await router.isReady()
  const pinia = createPinia()
  setActivePinia(pinia)
  seedConfig(pinia, showDrive)
  const wrapper = mount(HomeView, {
    global: {
      plugins: [pinia, router, { install(app: App) { setupElementPlus(app) } }],
    },
  })
  await flushPromises()
  return { wrapper, router }
}

beforeEach(() => {
  vi.clearAllMocks()
  mockArticles.mockResolvedValue({ items: [article] })
  mockFiles.mockResolvedValue({ items: [file] })
})

describe('首页聚合与失败隔离（H-01..H-05）', () => {
  it('两个区块独立请求，正常渲染并支持跳转', async () => {
    const { wrapper } = await mountHome()
    expect(mockArticles).toHaveBeenCalledTimes(1)
    expect(mockFiles).toHaveBeenCalledTimes(1)
    expect(wrapper.text()).toContain('最新文章标题')
    expect(wrapper.text()).toContain('public.md')
    expect(wrapper.text()).toContain('查看全部 →')
  })

  it('博客接口失败时最新文件照常显示，且不抛未捕获异常', async () => {
    mockArticles.mockRejectedValue(new Error('500'))
    const { wrapper } = await mountHome()
    expect(wrapper.text()).toContain('最新文章暂时无法加载')
    expect(wrapper.text()).toContain('public.md')
  })

  it('文件接口失败时最新博客照常显示，且不抛未捕获异常', async () => {
    mockFiles.mockRejectedValue(new Error('network down'))
    const { wrapper } = await mountHome()
    expect(wrapper.text()).toContain('最新文件暂时无法加载')
    expect(wrapper.text()).toContain('最新文章标题')
  })

  it('按站点配置显隐区块', async () => {
    const { wrapper } = await mountHome(false)
    expect(wrapper.text()).toContain('最新文章标题')
    expect(wrapper.text()).not.toContain('最新文件')
    expect(mockFiles).not.toHaveBeenCalled()
  })

  it('点击文件卡片跳到网盘并带上目录与高亮 ID', async () => {
    const { wrapper, router } = await mountHome()
    const btn = wrapper.findAll('button').find((b) => b.text().includes('public.md'))
    expect(btn).toBeDefined()
    await btn!.trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.name).toBe('front-drive')
    expect(router.currentRoute.value.query).toEqual({ dir: '1', highlight: '10' })
  })
})
