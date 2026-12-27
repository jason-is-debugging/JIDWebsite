import { useSiteConfigStore } from '@/stores/siteConfig'

/**
 * 轻量 SEO composable（O-01）
 *
 * ⚠️ 路由 meta.title 仍是标题主来源，本函数补齐 description / og:* 与站点名后缀。
 * ⚠️ 不依赖第三方 SEO 插件，避免给首屏引入额外体积。
 */

function setMeta(attr: 'name' | 'property', key: string, content: string | null): void {
  const selector = `meta[${attr}="${key}"]`
  let tag = document.head.querySelector<HTMLMetaElement>(selector)
  if (content === null) {
    tag?.remove()
    return
  }
  if (!tag) {
    tag = document.createElement('meta')
    tag.setAttribute(attr, key)
    document.head.appendChild(tag)
  }
  tag.setAttribute('content', content)
}

/** 由路由 meta 与站点配置更新文档 head */
export function updateSeoMeta(options: {
  title?: string
  description?: string | null
  image?: string | null
  url?: string
  type?: 'website' | 'article'
}): void {
  const store = useSiteConfigStore()
  const config = store.config
  const siteName = config?.siteName || store.siteName || 'JID Website'
  document.title = options.title ? `${options.title} · ${siteName}` : siteName

  const description =
    options.description ?? config?.seoDescription ?? config?.slogan ?? `${siteName} 的个人站点`
  setMeta('name', 'description', description)
  setMeta('property', 'og:site_name', siteName)
  setMeta('property', 'og:title', document.title)
  setMeta('property', 'og:description', description)
  setMeta('property', 'og:type', options.type ?? 'website')
  setMeta('property', 'og:image', options.image ?? config?.logoUrl ?? null)
  setMeta('property', 'og:url', options.url ?? window.location.href)
}
