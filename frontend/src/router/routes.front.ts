import type { RouteRecordRaw } from 'vue-router'

/**
 * 前台路由
 * 访客端与后台路由分开，前台页面共享 FrontLayout 骨架
 */
export const frontRoutes: RouteRecordRaw[] = [
  {
    path: '/',
    name: 'front-home',
    component: () => import('@/components/layout/FrontLayout.vue'),
    children: [
      {
        path: '',
        name: 'front-home-index',
        component: () => import('@/views/front/HomeView.vue'),
        meta: { title: '首页' },
      },
      {
        path: 'about',
        name: 'front-about',
        component: () => import('@/views/front/AboutView.vue'),
        meta: { title: '关于' },
      },
      {
        path: 'blog',
        name: 'front-blog',
        component: () => import('@/views/front/PlaceholderView.vue'),
        meta: { title: '博客', stage: '阶段三' },
      },
      {
        path: 'drive',
        name: 'front-drive',
        component: () => import('@/views/front/PlaceholderView.vue'),
        meta: { title: '网盘', stage: '阶段二' },
      },
    ],
  },
  {
    path: '/404',
    name: 'front-not-found',
    component: () => import('@/views/front/NotFoundView.vue'),
    meta: { title: '页面不存在' },
  },
  {
    // 兜底路由，捕获任意不存在的路径
    path: '/:pathMatch(.*)*',
    name: 'not-found',
    component: () => import('@/views/front/NotFoundView.vue'),
    meta: { title: '页面不存在' },
  },
]
