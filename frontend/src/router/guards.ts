import type { Router } from 'vue-router'
import { useSessionStore } from '@/stores/session'
import { useSetupStore } from '@/stores/setup'
import { isSafeRedirect, writeRedirect } from '@/api/token'
import { updateSeoMeta } from '@/composables/useSeoMeta'

/**
 * 全局路由守卫
 *
 * 执行顺序：
 *   1. 初始化页（setupOnly）：已初始化 → 重定向登录页
 *   2. 后台受保护路由：未初始化 → 导向初始化页；未登录 → 导向登录页并记目标地址
 *   3. 登录页且已登录 → 重定向后台
 *
 * 前端守卫只是第一道门，后端每个接口仍独立校验，前端拦过不代表后端可不校验
 */
export function installGuards(router: Router): void {
  router.beforeEach(async (to) => {
    const setupStore = useSetupStore()
    const sessionStore = useSessionStore()

    // 1. 初始化页：仅未初始化时可达
    if (to.meta.setupOnly === true) {
      const status = await setupStore.check()
      if (status?.initialized === true) {
        return { name: 'admin-login' }
      }
      return true
    }

    // 2. 后台受保护路由
    if (to.meta.requiresAuth === true || to.meta.requiresAdmin === true) {
      const setupStatus = await setupStore.check()
      // 站点未初始化：后台路由一律导向初始化页
      if (setupStatus && setupStatus.initialized === false) {
        return { name: 'admin-setup' }
      }

      // 会话状态未知时恢复登录态
      if (sessionStore.status === 'unknown') {
        await sessionStore.restore()
      }

      if (sessionStore.status !== 'authenticated') {
        // 记下原始目标地址，登录后跳回
        writeRedirect(to.fullPath)
        return { name: 'admin-login', query: { redirect: to.fullPath } }
      }
    }

    // 3. 已登录再访问登录页 → 直接进后台
    if (to.name === 'admin-login') {
      if (sessionStore.status === 'unknown') {
        await sessionStore.restore()
      }
      if (sessionStore.status === 'authenticated') {
        return { name: 'admin-dashboard' }
      }
    }

    return true
  })

  router.afterEach((to) => {
    updateSeoMeta({ title: to.meta.title, url: window.location.origin + to.fullPath })
  })
}

/**
 * 从 query 里取安全的回跳地址
 *
 * 只接受站内相对路径，防开放重定向。
 * 传 null / 非法值时返回 null，由调用方决定兜底到哪
 */
export function safeRedirectFrom(query: unknown): string | null {
  if (typeof query === 'string' && isSafeRedirect(query)) return query
  if (Array.isArray(query)) {
    const first = query[0]
    if (typeof first === 'string' && isSafeRedirect(first)) return first
  }
  return null
}
