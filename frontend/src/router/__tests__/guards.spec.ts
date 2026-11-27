import { beforeEach, describe, expect, it } from 'vitest'
import { createPinia, setActivePinia } from 'pinia'
import { createRouter, createMemoryHistory, type Router } from 'vue-router'
import { frontRoutes } from '@/router/routes.front'
import { adminRoutes } from '@/router/routes.admin'
import { installGuards } from '@/router/guards'
import { useSetupStore } from '@/stores/setup'
import { useSessionStore } from '@/stores/session'

/**
 * 路由守卫测试
 *
 * 覆盖三条分流规则：
 *   1. 站点未初始化 → 后台路由导向初始化页
 *   2. 未登录 → 导向登录页并记目标地址
 *   3. 已登录访问登录页 → 回到后台
 *
 * 注意：这些只是前端的**第一道门**，后端每个接口仍会独立校验，
 * 这里测的是前端分流逻辑本身是否正确
 */

/** 造一个只含受保护路由的最小路由表 */
function makeRouter(): Router {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      ...frontRoutes,
      ...adminRoutes,
      {
        path: '/mock-login',
        name: 'mock-login',
        component: { template: '<div />' },
      },
    ],
  })
  installGuards(router)
  return router
}

/** 桩掉 api 层，避免测试真的发请求 */
function stubApis(): void {
  const setupStore = useSetupStore()
  const sessionStore = useSessionStore()

  // 直接写内部状态，绕开 api
  setupStore.status = {
    initialized: true,
    webSetupAvailable: false,
    adminUsername: 'admin',
  }
  setupStore.checked = true
  sessionStore.status = 'anonymous'
}

describe('路由守卫', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  it('未初始化时后台路由导向初始化页', async () => {
    const router = makeRouter()
    const setupStore = useSetupStore()
    setupStore.status = { initialized: false, webSetupAvailable: true, adminUsername: null }
    setupStore.checked = true

    await router.push('/admin/site-config')
    expect(router.currentRoute.value.name).toBe('admin-setup')
  })

  it('已初始化时初始化页不可达，重定向到登录页', async () => {
    const router = makeRouter()
    stubApis()

    await router.push('/admin/setup')
    expect(router.currentRoute.value.name).toBe('admin-login')
  })

  it('未登录访问后台路由导向登录页并带上原目标', async () => {
    const router = makeRouter()
    stubApis()

    await router.push('/admin/site-config')
    expect(router.currentRoute.value.name).toBe('admin-login')
    expect(router.currentRoute.value.query.redirect).toBe('/admin/site-config')
  })

  it('已登录访问登录页直接进后台', async () => {
    const router = makeRouter()
    stubApis()
    const sessionStore = useSessionStore()
    sessionStore.status = 'authenticated'

    await router.push('/admin/login')
    // admin-dashboard 是重定向路由，最终落在 admin-site-config
    expect(router.currentRoute.value.path).toBe('/admin/site-config')
  })

  it('前台路由不需要登录即可访问', async () => {
    const router = makeRouter()
    stubApis()

    await router.push('/about')
    expect(router.currentRoute.value.name).toBe('front-about')
  })

  it('未知路径落到 404', async () => {
    const router = makeRouter()
    stubApis()

    await router.push('/no-such-page')
    expect(router.currentRoute.value.name).toBe('not-found')
  })
})
