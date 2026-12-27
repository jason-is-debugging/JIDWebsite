import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { updateSeoMeta } from '@/composables/useSeoMeta'
import { useSiteConfigStore } from '@/stores/siteConfig'

/** SEO 元信息更新（O-01）与错误兜底页（O-04） */
describe('SEO 与错误兜底', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    document.head.innerHTML = ''
  })

  it('按路由标题与站点配置更新 title / description / og 标签', () => {
    const store = useSiteConfigStore()
    store.$state.config = {
      version: 1,
      status: 'published',
      publishedAt: null,
      updatedAt: '',
      siteName: '我的博客',
      logoUrl: '/api/site-assets/logo.png',
      avatarUrl: null,
      slogan: '记录与分享',
      seoDescription: '站点简介',
      footerCopyright: null,
      icpNumber: null,
      aboutMd: null,
      email: null,
      socialLinks: [],
      home: { showBlog: true, showDrive: true, blogCount: 6, driveCount: 8 },
    }

    updateSeoMeta({ title: '关于', url: 'https://example.com/about', type: 'article' })

    expect(document.title).toBe('关于 · 我的博客')
    expect(document.head.querySelector('meta[name="description"]')?.getAttribute('content')).toBe(
      '站点简介',
    )
    expect(document.head.querySelector('meta[property="og:title"]')?.getAttribute('content')).toBe(
      '关于 · 我的博客',
    )
    expect(document.head.querySelector('meta[property="og:image"]')?.getAttribute('content')).toBe(
      '/api/site-assets/logo.png',
    )
    expect(document.head.querySelector('meta[property="og:type"]')?.getAttribute('content')).toBe(
      'article',
    )
  })

  it('文章详情可覆盖 description，且兜底文案不含堆栈', () => {
    updateSeoMeta({ title: '文章不存在', description: '页面走丢了' })
    expect(document.title).toContain('文章不存在')
    expect(document.head.querySelector('meta[name="description"]')?.getAttribute('content')).toBe(
      '页面走丢了',
    )
    expect(document.body.innerHTML).not.toContain('at ')
  })
})
