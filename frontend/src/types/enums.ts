/** 博客可见性 —— 与网盘权限是两套完全独立的配置 */
export type Visibility = 'public' | 'private' | 'draft'

/** 网盘文件权限 —— 与博客可见性互不联动 */
export type Permission = 'public' | 'private' | 'inherit'

/** 角色 —— 契约 §1.5 */
export type Role = 'guest' | 'admin'

/**
 * 网盘节点类型 —— 契约 §1.4
 *
 * ⚠️ **类型判定必须读这个字段**，不能用 `has_children` 推断：
 * 空目录与文件的 `has_children` 都是 false（设计决策 D21）。
 */
export type DriveNodeKind = 'file' | 'dir'

/** 网盘访问视角 —— 契约 §1.4。阶段二仅登记，不实现 */
export type DriveNodeRole = 'guest' | 'admin'

/**
 * 网盘权限的**实际生效值** —— 只有两种可能
 *
 * 与 `Permission`（自身标记，三种）语义不同，不可混用：
 * - `permission` → 权限面板三选一的选中态
 * - `effectivePermission` → 访客能不能看到
 */
export type EffectivePermission = 'public' | 'private'

/** 生效权限的来源 —— 契约 §3.1 */
export type PermissionSource = 'self' | 'inherited' | 'default'

/** 社交链接类型 —— 契约 §1.5 */
export type SocialLinkKind =
  | 'github'
  | 'email'
  | 'rss'
  | 'twitter'
  | 'weibo'
  | 'bilibili'
  | 'zhihu'
  | 'custom'

/** 站点配置版本状态 —— 契约 §1.5 */
export type SiteConfigStatus = 'draft' | 'published'

/** 社交链接类型的中文标签，供后台下拉选择 */
export const SOCIAL_LINK_KIND_LABELS: Record<SocialLinkKind, string> = {
  github: 'GitHub',
  email: '邮箱',
  rss: 'RSS',
  twitter: 'Twitter',
  weibo: '微博',
  bilibili: '哔哩哔哩',
  zhihu: '知乎',
  custom: '自定义',
}

/**
 * 各类型对应的 Element Plus 图标组件名
 * 统一只用 Element Plus 图标库，不混用第二套图标
 */
export const SOCIAL_LINK_KIND_ICONS: Record<SocialLinkKind, string> = {
  github: 'Link',
  email: 'Message',
  rss: 'Promotion',
  twitter: 'ChatDotRound',
  weibo: 'Position',
  bilibili: 'VideoCamera',
  zhihu: 'Reading',
  custom: 'Connection',
}
