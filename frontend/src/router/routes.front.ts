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
        component: () => import('@/views/front/BlogListView.vue'),
        meta: { title: '博客' },
      },
      {
        // ⚠️ **静态路径必须排在 `blog/:slug` 前面** ——
        //    否则 `search` 会被当成 slug 匹配，详情页会收到 id_or_slug='search'
        path: 'blog/search',
        name: 'front-blog-search',
        component: () => import('@/views/front/BlogSearchView.vue'),
        meta: { title: '搜索' },
      },
      {
        path: 'blog/:slug',
        name: 'front-blog-detail',
        component: () => import('@/views/front/BlogDetailView.vue'),
        meta: { title: '文章' },
      },
      {
        path: 'drive',
        name: 'front-drive',
        component: () => import('@/views/front/DriveView.vue'),
        meta: { title: '网盘' },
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
    path: '/500',
    name: 'front-server-error',
    component: () => import('@/views/front/ServerErrorView.vue'),
    meta: { title: '服务暂时不可用' },
  },
  {
    // 兜底路由，捕获任意不存在的路径
    path: '/:pathMatch(.*)*',
    name: 'not-found',
    component: () => import('@/views/front/NotFoundView.vue'),
    meta: { title: '页面不存在' },
  },
]
