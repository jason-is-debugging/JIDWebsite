import type { SocialLinkKind, SiteConfigStatus } from './enums'

/**
 * 社交链接 —— 契约 §2.3 的 JSON 结构
 *
 * `id` 是服务端生成的稳定标识（`sl_` + 16 位十六进制），契约 §2.3.1 明确：
 * 前端**必须**回传已有条目的 id，否则用户的编辑意图会丢失（服务端会重新分配）。
 *
 * 注意：id 的稳定性范围是「当前草稿 / 当前已发布版本」内，不跨版本延续。
 */
export interface SocialLink {
  /** 服务端生成的稳定标识；新增条目（尚未保存）时为 undefined */
  id?: string
  name: string
  kind: SocialLinkKind
  url: string
  /** 可空；为 null 时前端按 kind 推断默认图标 */
  icon: string | null
  enabled: boolean
  sortOrder: number
}

/** 首页聚合区块配置 */
export interface HomeSectionConfig {
  showBlog: boolean
  showDrive: boolean
  blogCount: number
  driveCount: number
}

/**
 * 前台使用的配置字段集合 —— 契约 §3.5.1
 * socialLinks 只含 enabled=true 的项（服务端已过滤）
 */
export interface PublicSiteConfig {
  version: number
  status: SiteConfigStatus
  publishedAt: string | null
  updatedAt: string
  siteName: string
  logoUrl: string | null
  avatarUrl: string | null
  slogan: string | null
  seoDescription: string | null
  footerCopyright: string | null
  icpNumber: string | null
  aboutMd: string | null
  email: string | null
  socialLinks: SocialLink[]
  home: HomeSectionConfig
}

/**
 * 后台使用的配置字段集合 —— 契约 §3.5.2
 * 与 PublicSiteConfig 的差异：
 *   1. socialLinks 返回全部项（含 enabled=false）
 *   2. 多出 version / status / source / publishedAt / hasUnpublishedChanges
 */
export interface DraftSiteConfig extends Omit<PublicSiteConfig, 'status' | 'publishedAt'> {
  status: SiteConfigStatus
  source: 'published' | 'draft'
  publishedAt: string | null
  hasUnpublishedChanges: boolean
}

/**
 * PUT /api/admin/site-config 的请求体 —— 契约 §3.5.3
 * 整表覆盖语义：所有字段必须提交，未提交的会被清空
 *
 * api/ 层会把这些 camelCase 字段转回 snake_case 再发出
 */
export interface SaveSiteConfigRequest {
  siteName: string
  logoUrl: string | null
  avatarUrl: string | null
  slogan: string | null
  seoDescription: string | null
  footerCopyright: string | null
  icpNumber: string | null
  aboutMd: string | null
  email: string | null
  socialLinks: SocialLink[]
  home: HomeSectionConfig
}

/** 保存草稿响应 —— 契约 §3.5.3 */
export interface SaveSiteConfigResponse {
  version: number
  status: SiteConfigStatus
  savedAt: string
  hasUnpublishedChanges: boolean
}

/** 发布响应 —— 契约 §3.5.4 */
export interface PublishSiteConfigResponse {
  version: number
  status: SiteConfigStatus
  publishedAt: string
  updatedAt: string
}

/** 放弃草稿响应 —— 契约 §3.5.5 */
export interface ResetSiteConfigResponse {
  version: number
  status: SiteConfigStatus
  source: 'published' | 'draft'
  resetAt: string
}

/**
 * 站点素材上传响应 —— 契约 §3.6.1
 *
 * ⚠️ `url` 已以 `/api/` 开头，是可直接用于 `<img src>` 的站内相对路径。
 *    **不要**再拼 baseURL（会变成 `/api/api/site-assets/...`）。
 */
export interface SiteAssetUploadResponse {
  /** 站内相对路径，直接给 `<img :src="url">` 用 */
  url: string
  /** 相对存储根 `storage/site/` 的路径，`/` 分隔。阶段二改网盘时用它换算节点 ID */
  path: string
  /** 服务端生成的最终文件名（不含原始文件名） */
  filename: string
  /** 实际探测到的 MIME 类型 */
  mime: string
  /** 文件字节数 */
  size: number
  /** 图片像素宽。探测失败时为 null —— 前端不得依赖它做逻辑判断 */
  width: number | null
  /** 图片像素高。探测失败时为 null —— 前端不得依赖它做逻辑判断 */
  height: number | null
}
