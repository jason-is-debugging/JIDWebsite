import type { RouteRecordRaw } from 'vue-router'

/**
 * 后台菜单元数据
 * 菜单由路由表的 meta.adminMenu 派生，加页面只改路由，不用改两处
 */
export interface AdminMenuMeta {
  title: string
  /** Element Plus 图标组件名 */
  icon: string
  order: number
  /** 阶段未实现的页面置灰 */
  disabled?: boolean
}

/** 路由 meta 的扩展 */
declare module 'vue-router' {
  interface RouteMeta {
    title?: string
    requiresAuth?: boolean
    requiresAdmin?: boolean
    /** 仅未初始化时可达 */
    setupOnly?: boolean
    adminMenu?: AdminMenuMeta
    /** 占位页所属阶段 */
    stage?: string
  }
}

/**
 * 后台路由
 * 所有需要登录的路由都挂在 AdminLayout 下，共享后台骨架
 */
export const adminRoutes: RouteRecordRaw[] = [
  {
    path: '/admin/login',
    name: 'admin-login',
    component: () => import('@/views/admin/LoginView.vue'),
    meta: { title: '登录' },
  },
  {
    path: '/admin/setup',
    name: 'admin-setup',
    component: () => import('@/views/admin/SetupView.vue'),
    meta: { title: '初始化站点', setupOnly: true },
  },
  {
    path: '/admin',
    component: () => import('@/components/admin/AdminLayout.vue'),
    meta: { requiresAuth: true, requiresAdmin: true },
    children: [
      {
        path: '',
        name: 'admin-dashboard',
        redirect: { name: 'admin-site-config' },
      },
      {
        path: 'site-config',
        name: 'admin-site-config',
        component: () => import('@/views/admin/SiteConfigView.vue'),
        meta: {
          title: '站点配置',
          requiresAuth: true,
          requiresAdmin: true,
          adminMenu: { title: '站点配置', icon: 'Setting', order: 10 },
        },
      },
      {
        path: 'articles',
        name: 'admin-articles',
        component: () => import('@/views/front/PlaceholderView.vue'),
        meta: {
          title: '博客管理',
          requiresAuth: true,
          requiresAdmin: true,
          stage: '阶段三',
          adminMenu: { title: '博客管理', icon: 'Document', order: 20, disabled: true },
        },
      },
      {
        path: 'categories',
        name: 'admin-categories',
        component: () => import('@/views/front/PlaceholderView.vue'),
        meta: {
          title: '分类标签',
          requiresAuth: true,
          requiresAdmin: true,
          stage: '阶段三',
          adminMenu: { title: '分类标签', icon: 'Collection', order: 30, disabled: true },
        },
      },
      {
        path: 'drive',
        name: 'admin-drive',
        component: () => import('@/views/front/PlaceholderView.vue'),
        meta: {
          title: '网盘管理',
          requiresAuth: true,
          requiresAdmin: true,
          stage: '阶段二',
          adminMenu: { title: '网盘管理', icon: 'Folder', order: 40, disabled: true },
        },
      },
    ],
  },
]

/**
 * 从路由表派生后台菜单
 * 只取带 adminMenu 的路由，按 order 升序
 */
export function getAdminMenu(): { title: string; icon: string; order: number; disabled: boolean; path: string }[] {
  const items: { title: string; icon: string; order: number; disabled: boolean; path: string }[] = []

  function walk(routes: RouteRecordRaw[], parentPath: string): void {
    for (const route of routes) {
      const fullPath = route.path.startsWith('/')
        ? route.path
        : `${parentPath}/${route.path}`.replace(/\/+/g, '/')

      if (route.meta?.adminMenu) {
        items.push({
          title: route.meta.adminMenu.title,
          icon: route.meta.adminMenu.icon,
          order: route.meta.adminMenu.order,
          disabled: route.meta.adminMenu.disabled ?? false,
          // 置灰项不带路径，点击不跳转
          path: route.meta.adminMenu.disabled ? '' : fullPath,
        })
      }

      if (route.children && route.children.length > 0) {
        walk(route.children, fullPath)
      }
    }
  }

  walk(adminRoutes, '')
  return items.sort((a, b) => a.order - b.order)
}
