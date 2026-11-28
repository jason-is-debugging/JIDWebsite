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

  // 5xxxx 网盘（契约 §1.5）
  NODE_NOT_FOUND = 50001,
  NAME_CONFLICT = 50002,
  PATH_OUT_OF_ROOT = 50003,
  NODE_TYPE_NOT_ALLOWED = 50004,
  /** 根目录不能删除 / 移动 / 改名 / 设权限 */
  ROOT_NODE_PROTECTED = 50005,
  /** 不能把节点移动到它自己的子目录下 */
  MOVE_INTO_OWN_DESCENDANT = 50006,
  /** 文件名不合法（含路径穿越字符、扩展名被拒） */
  INVALID_FILE_NAME = 50007,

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
  /** 仅失败时出现，追踪用。保持 snake_case，不参与键名转换 */
  request_id?: string
  /** 字段级错误数组 —— 契约 §1.2.1，可选 */
  errors?: ApiFieldError[]
}

/**
 * 字段级错误 —— 契约 §1.2.1
 *
 * `field` 是后端的**原始点号路径**（`email`、`home.blog_count`、`social_links[2].url`）。
 *
 * ⚠️ 契约 §1.8 明确豁免：`errors[].field` **不做 camelCase 转换**。
 *    转了就与后端校验路径对不上，字段级高亮会**静默失效**（不报错，但功能不对）。
 */
export interface ApiFieldError {
  /** 后端原始点号路径，原样透传 */
  field: string
  message: string
}

/** 分页请求参数 —— 契约 §1.4；前端类型用 camelCase，api/ 层转回 snake_case */
export interface PageQuery {
  page: number
  pageSize: number
}

/** 分页响应结构 —— 契约 §1.4 */
export interface PageResult<T> {
  items: T[]
  total: number
  page: number
  pageSize: number
}

/** 归一后的前端错误对象 */
export class ApiError extends Error {
  readonly code: number
  readonly requestId?: string
  /**
   * 字段级错误数组 —— 契约 §1.2.1
   *
   * 后端没做字段级定位时**整个字段不出现**（不是空数组），前端必须容忍 undefined。
   * 用数组而不是 Record：契约的 `field` 是路径不是唯一 key，Record 会丢重复字段。
   */
  readonly fieldErrors?: ApiFieldError[]

  constructor(
    code: number,
    message: string,
    requestId?: string,
    fieldErrors?: ApiFieldError[],
  ) {
    super(message)
    this.name = 'ApiError'
    this.code = code
    this.requestId = requestId
    this.fieldErrors = fieldErrors
  }

  /**
   * 取某个字段的错误文案
   *
   * @param field 后端点号路径，如 `social_links[2].url`
   */
  getFieldMessage(field: string): string | undefined {
    return this.fieldErrors?.find((e) => e.field === field)?.message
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
