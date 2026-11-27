import { createRouter, createWebHistory } from 'vue-router'
import { frontRoutes } from '@/router/routes.front'
import { adminRoutes } from '@/router/routes.admin'
import { installGuards } from '@/router/guards'
import { useSiteConfigStore } from '@/stores/siteConfig'

/**
 * 路由表装配
 * 前台与后台用两个独立的布局组件（结构差异大，不适合合并）
 */
export const router = createRouter({
  history: createWebHistory(),
  routes: [...frontRoutes, ...adminRoutes],
  scrollBehavior(to, _from, savedPosition) {
    // 浏览器前进后退恢复原滚动位置
    if (savedPosition) return savedPosition
    // 锚点跳转：顶栏是 sticky 的，用 scroll-margin-top 让标题不被遮住
    if (to.hash) return { el: to.hash, top: 96, behavior: 'smooth' }
    return { top: 0 }
  },
})

installGuards(router)

/**
 * 设置文档标题
 * 站点名从配置 store 取，取不到降级为固定文案
 */
export function updateDocumentTitle(title?: string): void {
  const store = useSiteConfigStore()
  const siteName = store.config?.site_name || store.siteName || 'JID Website'
  document.title = title ? `${title} · ${siteName}` : siteName
}
