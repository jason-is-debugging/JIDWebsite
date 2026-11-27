/** 博客可见性 —— 与网盘权限是两套完全独立的配置 */
export type Visibility = 'public' | 'private' | 'draft'

/** 网盘文件权限 —— 与博客可见性互不联动 */
export type Permission = 'public' | 'private' | 'inherit'

/** 角色 —— 契约 §1.5 */
export type Role = 'guest' | 'admin'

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
