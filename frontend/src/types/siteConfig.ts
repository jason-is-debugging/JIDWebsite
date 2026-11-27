import type { SocialLinkKind, SiteConfigStatus } from './enums'

/**
 * 社交链接 —— 契约 §2.3 的 JSON 结构
 * 注意：数组元素本身没有 id，排序靠 sort_order
 */
export interface SocialLink {
  name: string
  kind: SocialLinkKind
  url: string
  icon: string | null
  enabled: boolean
  sort_order: number
}

/** 首页聚合区块配置 */
export interface HomeSectionConfig {
  show_blog: boolean
  show_drive: boolean
  blog_count: number
  drive_count: number
}

/**
 * 前台使用的配置字段集合 —— 契约 §3.5.1
 * social_links 只含 enabled=true 的项（服务端已过滤）
 */
export interface PublicSiteConfig {
  version: number
  status: SiteConfigStatus
  published_at: string | null
  updated_at: string
  site_name: string
  logo_url: string | null
  avatar_url: string | null
  slogan: string | null
  seo_description: string | null
  footer_copyright: string | null
  icp_number: string | null
  about_md: string | null
  email: string | null
  social_links: SocialLink[]
  home: HomeSectionConfig
}

/**
 * 后台使用的配置字段集合 —— 契约 §3.5.2
 * 与 PublicSiteConfig 的差异：
 *   1. social_links 返回全部项（含 enabled=false）
 *   2. 多出 version / status / source / published_at / has_unpublished_changes
 */
export interface DraftSiteConfig extends Omit<PublicSiteConfig, 'status' | 'published_at'> {
  status: SiteConfigStatus
  source: 'published' | 'draft'
  published_at: string | null
  has_unpublished_changes: boolean
}

/**
 * PUT /api/admin/site-config 的请求体 —— 契约 §3.5.3
 * 整表覆盖语义：所有字段必须提交，未提交的会被清空
 */
export interface SaveSiteConfigRequest {
  site_name: string
  logo_url: string | null
  avatar_url: string | null
  slogan: string | null
  seo_description: string | null
  footer_copyright: string | null
  icp_number: string | null
  about_md: string | null
  email: string | null
  social_links: SocialLink[]
  home: HomeSectionConfig
}

/** 保存草稿响应 —— 契约 §3.5.3 */
export interface SaveSiteConfigResponse {
  version: number
  status: SiteConfigStatus
  saved_at: string
  has_unpublished_changes: boolean
}

/** 发布响应 —— 契约 §3.5.4 */
export interface PublishSiteConfigResponse {
  version: number
  status: SiteConfigStatus
  published_at: string
  updated_at: string
}

/** 放弃草稿响应 —— 契约 §3.5.5 */
export interface ResetSiteConfigResponse {
  version: number
  status: SiteConfigStatus
  source: 'published' | 'draft'
  reset_at: string
}
