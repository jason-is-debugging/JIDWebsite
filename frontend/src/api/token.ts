import { ApiCode, type ApiEnvelope, type ApiFieldError } from '@/types/common'

/** 令牌存取键：与后端约定的 Bearer 通道配合，Cookie 通道由浏览器自动携带 */
const TOKEN_STORAGE_KEY = 'jid_session_token'

/** 登录后要跳转的目标地址在 sessionStorage 中暂存，跨标签页不共享 */
const REDIRECT_STORAGE_KEY = 'jid_login_redirect'

/** token 读取器由 session store 注入，避免 api 层反向依赖 store 造成循环引用 */
let tokenProvider: () => string | null = () => null

export function setTokenProvider(provider: () => string | null): void {
  tokenProvider = provider
}

export function readToken(): string | null {
  return tokenProvider()
}

export function writeToken(token: string | null): void {
  if (token) {
    localStorage.setItem(TOKEN_STORAGE_KEY, token)
  } else {
    localStorage.removeItem(TOKEN_STORAGE_KEY)
  }
}

/** 记住登录后要回跳的地址 */
export function writeRedirect(path: string): void {
  sessionStorage.setItem(REDIRECT_STORAGE_KEY, path)
}

export function readRedirect(): string | null {
  return sessionStorage.getItem(REDIRECT_STORAGE_KEY)
}

export function clearRedirect(): void {
  sessionStorage.removeItem(REDIRECT_STORAGE_KEY)
}

/**
 * 校验 redirect 是站内相对路径
 * 以 / 开头且不以 // 开头，防止开放重定向（跳到外站）
 */
export function isSafeRedirect(path: unknown): path is string {
  return typeof path === 'string' && path.startsWith('/') && !path.startsWith('//')
}

/** 访客端的公开接口路径，收到 401 时不跳登录页（那是异常情况，不是会话过期） */
const PUBLIC_PATHS = ['/site-config', '/setup/status', '/health']

export function isPublicPath(url: string): boolean {
  const path = url.split('?')[0]
  return PUBLIC_PATHS.some((p) => path.endsWith(p))
}

/** HTTP 状态码到错误码的兜底映射，用于响应体不可解析的情况 */
export const HTTP_STATUS_FALLBACK: Record<number, number> = {
  400: ApiCode.PARAM_INVALID,
  401: ApiCode.UNAUTHENTICATED,
  403: ApiCode.FORBIDDEN,
  404: ApiCode.RESOURCE_NOT_VISIBLE,
  409: ApiCode.INTERNAL_ERROR,
  413: ApiCode.PAYLOAD_TOO_LARGE,
  422: ApiCode.VALIDATION_FAILED,
  429: ApiCode.RATE_LIMITED,
  500: ApiCode.INTERNAL_ERROR,
  503: ApiCode.DATABASE_UNAVAILABLE,
}

/**
 * 会话失效的三种错误码都触发跳登录页
 * 注意 20003 ACCOUNT_LOCKED 是 429，不是 401，不走这里
 */
export const SESSION_EXPIRED_CODES: readonly number[] = [
  ApiCode.UNAUTHENTICATED,
  ApiCode.SESSION_EXPIRED,
  ApiCode.TOKEN_INVALID,
]

/** 401 跳转的实际实现由 router 层注入，避免 api 层依赖 router 造成循环引用 */
let redirectImpl: ((path: string) => void) | null = null

export function setRedirectImplementation(impl: (path: string) => void): void {
  redirectImpl = impl
}

export function redirectToLogin(target: string): void {
  redirectImpl?.(target)
}

/**
 * 解析字段级错误数组 —— 契约 §1.2.1
 *
 * - `errors` **可选**：后端没做字段级定位时整个字段不出现（不是空数组）
 * - `field` 保持后端**原始点号路径**（`social_links[2].url`），
 *   契约 §1.8 明确豁免键名转换 —— 转了就与后端校验路径对不上，字段级高亮会静默失效
 */
function parseFieldErrors(raw: unknown): ApiFieldError[] | undefined {
  if (!Array.isArray(raw)) return undefined
  const result: ApiFieldError[] = []
  for (const item of raw) {
    if (typeof item !== 'object' || item === null) continue
    const candidate = item as Partial<ApiFieldError>
    if (typeof candidate.field !== 'string' || typeof candidate.message !== 'string') continue
    // 版本号只在后端给了数字时才带上 —— 不能把 undefined 当 0，
    // 「用我的覆盖」会拿 0 去重发，那等于把文章版本重置了。
    const parsed: ApiFieldError = { field: candidate.field, message: candidate.message }
    if (typeof candidate.expected_revision === 'number') {
      parsed.expected_revision = candidate.expected_revision
    }
    if (typeof candidate.current_revision === 'number') {
      parsed.current_revision = candidate.current_revision
    }
    result.push(parsed)
  }
  // 解析出来是空数组时视为"没有字段级信息"，返回 undefined 与契约的"整个字段不出现"一致
  return result.length > 0 ? result : undefined
}

/** 从失败响应里解析出统一响应体；不是契约格式时返回 null */
export function parseEnvelope(body: unknown): ApiEnvelope<unknown> | null {
  if (typeof body !== 'object' || body === null) return null
  const candidate = body as Partial<ApiEnvelope<unknown>>
  if (typeof candidate.code !== 'number') return null
  return {
    code: candidate.code,
    message: typeof candidate.message === 'string' ? candidate.message : '',
    data: candidate.data ?? null,
    request_id: typeof candidate.request_id === 'string' ? candidate.request_id : undefined,
    errors: parseFieldErrors(candidate.errors),
  }
}
