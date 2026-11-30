import type { RouteRecordRaw } from 'vue-router'

/**
 * 后台菜单元数据
 * 菜单由路由表的 meta.adminMenu 派生，加页面只改路由，不用改两处
 */
export interface AdminMenuMeta {
  title: string
  /** Element Plus 图标组件名 */
  icon: string
  /**
   * 分组标题 —— 界面设计 §3.6 要求侧边栏是「分组标题 + 菜单项」结构
   * 无分组时留空（如仪表盘）
   */
  group?: string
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
          adminMenu: {
            title: '站点配置',
            icon: 'Setting',
            group: '外观与内容',
            order: 10,
          },
        },
      },
      {
        path: 'site-config#about',
        name: 'admin-about-content',
        component: () => import('@/views/admin/SiteConfigView.vue'),
        meta: {
          title: '关于页正文',
          requiresAuth: true,
          requiresAdmin: true,
          adminMenu: {
            title: '关于页正文',
            icon: 'Document',
            group: '外观与内容',
            order: 20,
          },
        },
      },
      {
        path: 'articles',
        name: 'admin-articles',
        component: () => import('@/views/admin/BlogAdminListView.vue'),
        meta: {
          title: '博客管理',
          requiresAuth: true,
          requiresAdmin: true,
          adminMenu: {
            title: '博客管理',
            icon: 'EditPen',
            group: '博客',
            order: 30,
          },
        },
      },
      {
        path: 'articles/new',
        name: 'admin-article-new',
        component: () => import('@/views/admin/BlogEditorView.vue'),
        meta: {
          title: '新建文章',
          requiresAuth: true,
          requiresAdmin: true,
        },
      },
      {
        path: 'articles/:id/edit',
        name: 'admin-article-edit',
        component: () => import('@/views/admin/BlogEditorView.vue'),
        meta: {
          title: '编辑文章',
          requiresAuth: true,
          requiresAdmin: true,
        },
      },
      {
        path: 'categories',
        name: 'admin-categories',
        component: () => import('@/views/admin/CategoryAdminView.vue'),
        meta: {
          title: '分类管理',
          requiresAuth: true,
          requiresAdmin: true,
          adminMenu: {
            title: '分类管理',
            icon: 'Collection',
            group: '博客',
            order: 40,
          },
        },
      },
      {
        path: 'tags',
        name: 'admin-tags',
        component: () => import('@/views/admin/TagAdminView.vue'),
        meta: {
          title: '标签管理',
          requiresAuth: true,
          requiresAdmin: true,
          adminMenu: {
            title: '标签管理',
            icon: 'PriceTag',
            group: '博客',
            order: 45,
          },
        },
      },
      {
        path: 'drive',
        name: 'admin-drive',
        component: () => import('@/views/admin/DriveAdminView.vue'),
        meta: {
          title: '网盘管理',
          requiresAuth: true,
          requiresAdmin: true,
          adminMenu: {
            title: '网盘管理',
            icon: 'Folder',
            group: '网盘',
            order: 50,
          },
        },
      },
      {
        path: 'drive-media',
        name: 'admin-drive-media',
        component: () => import('@/views/front/PlaceholderView.vue'),
        meta: {
          title: '媒体资源库',
          requiresAuth: true,
          requiresAdmin: true,
          stage: '阶段二',
          adminMenu: {
            title: '媒体资源库',
            icon: 'Picture',
            group: '网盘',
            order: 60,
            disabled: true,
          },
        },
      },
    ],
  },
]

/** 后台菜单项 */
export interface AdminMenuItem {
  title: string
  icon: string
  order: number
  disabled: boolean
  path: string
  /** 所属分组；空串表示无分组 */
  group: string
}

/** 后台菜单分组 */
export interface AdminMenuGroup {
  /** 分组标题；空串表示无分组 */
  title: string
  items: AdminMenuItem[]
}

/**
 * 从路由表派生后台菜单
 * 只取带 adminMenu 的路由，按 order 升序，再按 group 分组
 */
export function getAdminMenu(): AdminMenuItem[] {
  const items: AdminMenuItem[] = []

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
          group: route.meta.adminMenu.group ?? '',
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

/**
 * 把菜单项按 group 分组
 *
 * 无分组的项排在最前（作为独立一组），其余按首次出现的顺序排列
 */
export function groupAdminMenu(items: AdminMenuItem[]): AdminMenuGroup[] {
  const groups: AdminMenuGroup[] = []
  const byTitle = new Map<string, AdminMenuGroup>()

  for (const item of items) {
    let group = byTitle.get(item.group)
    if (!group) {
      group = { title: item.group, items: [] }
      byTitle.set(item.group, group)
      groups.push(group)
    }
    group.items.push(item)
  }

  return groups
}
