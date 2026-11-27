/** 格式化工具 —— 时间与文本的统一处理 */

/**
 * 格式化时间为本地可读字符串
 * 后端统一给 ISO 8601 UTC（契约 §1.5），前端统一在这里格式化
 */
export function formatDateTime(iso: string | null | undefined): string {
  if (!iso) return '—'
  const date = new Date(iso)
  if (Number.isNaN(date.getTime())) return '—'
  const pad = (n: number): string => String(n).padStart(2, '0')
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}`
}

/** 格式化为日期（YYYY-MM-DD） */
export function formatDate(iso: string | null | undefined): string {
  if (!iso) return '—'
  const date = new Date(iso)
  if (Number.isNaN(date.getTime())) return '—'
  const pad = (n: number): string => String(n).padStart(2, '0')
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`
}

/** 当前年份，用于页脚自动版权 */
export function currentYear(): number {
  return new Date().getFullYear()
}

/**
 * 截断文本并补省略号
 * 设计要求 Slogan 最多两行、60 字，超出部分省略
 */
export function truncate(text: string, max: number): string {
  if (text.length <= max) return text
  return `${text.slice(0, max)}…`
}

/**
 * 规范化图片 / 链接地址
 * 允许 http/https 与站内相对路径；裸邮箱补 mailto: 前缀
 */
export function normalizeUrl(url: string): string {
  const trimmed = url.trim()
  if (!trimmed) return ''
  if (/^https?:\/\//i.test(trimmed)) return trimmed
  if (trimmed.startsWith('/')) return trimmed
  if (trimmed.startsWith('#')) return trimmed
  if (/^mailto:/i.test(trimmed)) return trimmed
  if (trimmed.includes('@')) return `mailto:${trimmed}`
  return trimmed
}

/** 取站点名首字，用作文字 Logo / 头像占位 */
export function initialOf(name: string): string {
  return name.trim().charAt(0) || '·'
}
