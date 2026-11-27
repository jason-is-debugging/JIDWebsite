/**
 * 后端业务错误码 —— 对齐 backend-lead 契约 §1.6
 * 前端只依赖 code 做业务判断，HTTP 状态码仅用于日志
 */
export enum ApiCode {
  OK = 0,

  // 1xxxx 通用 / 参数
  PARAM_MISSING = 10001,
  PARAM_INVALID = 10002,
  VALIDATION_FAILED = 10003,
  CSRF_REJECTED = 10004,
  PAYLOAD_TOO_LARGE = 10005,
  METHOD_NOT_ALLOWED = 10006,
  RATE_LIMITED = 10007,

  // 2xxxx 认证与会话
  UNAUTHENTICATED = 20001,
  SESSION_EXPIRED = 20002,
  ACCOUNT_LOCKED = 20003,
  INVALID_CREDENTIALS = 20004,
  TOKEN_INVALID = 20005,

  // 3xxxx 权限
  FORBIDDEN = 30001,
  RESOURCE_NOT_VISIBLE = 30002,

  // 6xxxx 配置与系统
  CONFIG_INVALID = 60001,
  DATABASE_UNAVAILABLE = 60002,
  INTERNAL_ERROR = 60003,
  STATIC_ASSET_MISSING = 60004,

  // 7xxxx 管理员与初始化
  ALREADY_INITIALIZED = 70001,
  NOT_INITIALIZED = 70002,
  USERNAME_TAKEN = 70003,
}

/** 后端统一响应包装 —— 契约 §1.2 */
export interface ApiEnvelope<T> {
  code: number
  message: string
  data: T | null
  /** 仅失败时出现，追踪用 */
  request_id?: string
}

/** 分页请求参数 —— 契约 §1.4，注意是 snake_case */
export interface PageQuery {
  page: number
  page_size: number
}

/** 分页响应结构 —— 契约 §1.4 */
export interface PageResult<T> {
  items: T[]
  total: number
  page: number
  page_size: number
}

/** 归一后的前端错误对象 */
export class ApiError extends Error {
  readonly code: number
  readonly requestId?: string
  /**
   * 字段级错误，key 为字段名。
   * 契约 §1.2 的失败响应目前没有字段级错误数组，本字段恒为 undefined，保留位置便于后续扩展
   */
  readonly fieldErrors?: Record<string, string>

  constructor(code: number, message: string, requestId?: string, fieldErrors?: Record<string, string>) {
    super(message)
    this.name = 'ApiError'
    this.code = code
    this.requestId = requestId
    this.fieldErrors = fieldErrors
  }
}

/**
 * 需要跳转登录页的会话失效错误码
 * 契约 §3.4.3：20001 / 20002 / 20005 三种都当作"需要重新登录"
 */
export const SESSION_EXPIRED_CODES: readonly number[] = [
  ApiCode.UNAUTHENTICATED,
  ApiCode.SESSION_EXPIRED,
  ApiCode.TOKEN_INVALID,
]

/**
 * "配置尚未发布"的判定码
 * 契约 §3.5.1：从未发布过配置时返回 404 + 10003，这是全新部署的正常状态，不是故障
 */
export const CONFIG_NOT_PUBLISHED_CODE = ApiCode.VALIDATION_FAILED
