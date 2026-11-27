import type { DraftSiteConfig, SaveSiteConfigRequest, SocialLink } from '@/types/siteConfig'

/**
 * 站点配置表单的纯逻辑
 *
 * 从 SiteConfigView.vue 抽出来，让页面只负责交互与渲染。
 * 全部是纯函数 —— 可以单独测试，也便于阶段二/三复用同一套组装逻辑
 */

/**
 * 表单草稿
 *
 * 用可空字符串而不是 string | null，让 el-input 直接双向绑定；
 * 空字符串在提交时统一转成 null
 */
export interface SiteConfigForm {
  siteName: string
  logoUrl: string
  avatarUrl: string
  slogan: string
  seoDescription: string
  footerCopyright: string
  icpNumber: string
  aboutMd: string
  email: string
  socialLinks: SocialLink[]
  home: {
    showBlog: boolean
    showDrive: boolean
    blogCount: number
    driveCount: number
  }
}

/**
 * 字段级错误
 *
 * 用具名接口而非 Record<string, string> ——
 * 模板里 `fieldErrors.xxx` 才能有精确类型
 */
export interface FieldErrors {
  siteName: string
  slogan: string
  seoDescription: string
  email: string
  logoUrl: string
  avatarUrl: string
  icpNumber: string
  footerCopyright: string
}

/** 字段错误的所有键 */
export const FIELD_ERROR_KEYS: readonly (keyof FieldErrors)[] = [
  'siteName',
  'slogan',
  'seoDescription',
  'email',
  'logoUrl',
  'avatarUrl',
  'icpNumber',
  'footerCopyright',
]

/** 空白表单 */
export function createEmptyForm(): SiteConfigForm {
  return {
    siteName: '',
    logoUrl: '',
    avatarUrl: '',
    slogan: '',
    seoDescription: '',
    footerCopyright: '',
    icpNumber: '',
    aboutMd: '',
    email: '',
    socialLinks: [],
    home: {
      showBlog: true,
      showDrive: true,
      blogCount: 5,
      driveCount: 5,
    },
  }
}

/** 空白字段错误 */
export function createEmptyFieldErrors(): FieldErrors {
  return {
    siteName: '',
    slogan: '',
    seoDescription: '',
    email: '',
    logoUrl: '',
    avatarUrl: '',
    icpNumber: '',
    footerCopyright: '',
  }
}

/**
 * 契约 §2.3.1 的 `id` 是服务端生成的稳定标识
 *
 * 前端**必须**回传已有条目的 id，否则服务端视为新条目、重新分配 id，
 * 用户的编辑意图会丢失。id 不存在说明是本地新增的行，不带即可
 */
export function normalizeSocialLinks(links: SocialLink[]): SocialLink[] {
  return links.map((link) => ({
    ...(link.id ? { id: link.id } : {}),
    name: link.name.trim(),
    kind: link.kind,
    url: link.url.trim(),
    icon: link.icon,
    enabled: link.enabled,
    // 提交前把排序归一化为 1..n 连续值（id 是身份语义，排序是排序语义，两者职责不同）
    sortOrder: 0,
  }))
}

/** 用草稿数据填充表单 */
export function applyDraftToForm(draft: DraftSiteConfig): SiteConfigForm {
  return {
    siteName: draft.siteName,
    logoUrl: draft.logoUrl ?? '',
    avatarUrl: draft.avatarUrl ?? '',
    slogan: draft.slogan ?? '',
    seoDescription: draft.seoDescription ?? '',
    footerCopyright: draft.footerCopyright ?? '',
    icpNumber: draft.icpNumber ?? '',
    aboutMd: draft.aboutMd ?? '',
    email: draft.email ?? '',
    // 逐项复制，避免与 store 里的对象共享引用
    socialLinks: draft.socialLinks.map((link) => ({ ...link })),
    home: {
      showBlog: draft.home.showBlog,
      showDrive: draft.home.showDrive,
      blogCount: draft.home.blogCount,
      driveCount: draft.home.driveCount,
    },
  }
}

/** 空字符串统一转成 null */
function orNull(value: string): string | null {
  const trimmed = value.trim()
  return trimmed ? trimmed : null
}

/** Logo / 头像地址校验：站内相对路径或 http(s) URL */
export function validateAssetUrl(value: string): string {
  if (!value.trim()) return ''
  const trimmed = value.trim()
  const isRelative = trimmed.startsWith('/') && !trimmed.startsWith('//')
  const isHttp = /^https?:\/\//i.test(trimmed)
  if (!isRelative && !isHttp) return '需为以 / 开头的站内路径或 http(s) 链接'
  if (trimmed.length > 512) return '最长 512 个字符'
  return ''
}

/**
 * 客户端校验 —— 后端还会再校验一遍，这里先给出即时提示
 *
 * 上限与后端校验、契约 §1.9 一致
 */
export function validateForm(form: SiteConfigForm, errors: FieldErrors): boolean {
  errors.siteName = form.siteName.trim() ? '' : '请输入站点名称'
  errors.slogan = form.slogan.length > 60 ? '最多 60 字' : ''
  errors.seoDescription = form.seoDescription.length > 160 ? '最多 160 字' : ''
  errors.footerCopyright = form.footerCopyright.length > 200 ? '最多 200 字' : ''
  errors.icpNumber = form.icpNumber.length > 64 ? '最多 64 字' : ''

  const email = form.email.trim()
  errors.email = !email ? '' : email.includes('@') ? '' : '邮箱地址格式不正确'

  errors.logoUrl = validateAssetUrl(form.logoUrl)
  errors.avatarUrl = validateAssetUrl(form.avatarUrl)

  return !FIELD_ERROR_KEYS.some((key) => Boolean(errors[key]))
}

/**
 * 组装提交体 —— 必须包含全部字段（PUT 整表覆盖语义）
 *
 * api/ 层会把 camelCase 字段转回 snake_case 再发出
 */
export function buildSaveRequest(form: SiteConfigForm): SaveSiteConfigRequest {
  const links = normalizeSocialLinks(form.socialLinks)
  // 归一化排序：1..n 连续值
  links.forEach((link, index) => {
    link.sortOrder = index + 1
  })

  return {
    siteName: form.siteName.trim(),
    logoUrl: orNull(form.logoUrl),
    avatarUrl: orNull(form.avatarUrl),
    slogan: orNull(form.slogan),
    seoDescription: orNull(form.seoDescription),
    footerCopyright: orNull(form.footerCopyright),
    icpNumber: orNull(form.icpNumber),
    aboutMd: form.aboutMd.trim() ? form.aboutMd : null,
    email: orNull(form.email),
    socialLinks: links,
    home: {
      showBlog: form.home.showBlog,
      showDrive: form.home.showDrive,
      blogCount: form.home.blogCount,
      driveCount: form.home.driveCount,
    },
  }
}
