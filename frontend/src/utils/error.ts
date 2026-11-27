import { ApiCode } from '@/types/common'

/**
 * 错误码 → 用户可读文案
 *
 * 后端返回的 message 本身已是可直接展示的中文文案（契约 §1.2），
 * 这里只作为 message 缺失时的兜底
 */
const CODE_MESSAGES: Record<number, string> = {
  [ApiCode.PARAM_MISSING]: '缺少必要参数',
  [ApiCode.PARAM_INVALID]: '参数格式不正确',
  [ApiCode.VALIDATION_FAILED]: '提交内容不符合要求',
  [ApiCode.CSRF_REJECTED]: '请求来源校验失败，请刷新页面后重试',
  [ApiCode.PAYLOAD_TOO_LARGE]: '请求内容过大',
  [ApiCode.METHOD_NOT_ALLOWED]: '请求方法不被允许',
  [ApiCode.RATE_LIMITED]: '操作过于频繁，请稍后再试',

  [ApiCode.UNAUTHENTICATED]: '登录状态已失效，请重新登录',
  [ApiCode.SESSION_EXPIRED]: '登录状态已失效，请重新登录',
  [ApiCode.ACCOUNT_LOCKED]: '登录失败次数过多，账号已被临时锁定',
  [ApiCode.INVALID_CREDENTIALS]: '用户名或密码错误',
  [ApiCode.TOKEN_INVALID]: '登录状态已失效，请重新登录',

  [ApiCode.FORBIDDEN]: '没有权限执行该操作',
  [ApiCode.RESOURCE_NOT_VISIBLE]: '资源不存在或不可见',

  [ApiCode.CONFIG_INVALID]: '服务端配置缺失或非法',
  [ApiCode.DATABASE_UNAVAILABLE]: '数据库连接失败，请检查数据库服务',
  [ApiCode.INTERNAL_ERROR]: '服务器内部错误，请稍后再试',
  [ApiCode.STATIC_ASSET_MISSING]: '前端资源未构建，请先执行前端构建',

  [ApiCode.ALREADY_INITIALIZED]: '站点已完成初始化，无法重复执行',
  [ApiCode.NOT_INITIALIZED]: '站点尚未初始化，请先完成初始化',
  [ApiCode.USERNAME_TAKEN]: '该用户名已被占用，请换一个',
}

/**
 * 契约兼容别名
 * backend-lead 的 §3.3.2 / §3.4.1 / §八.4 里出现过 60005 与 40005，
 * 但 §1.6 码表里并不存在这两个码。这里做别名映射，
 * 无论后端最终改哪边前端都能跑
 */
const CODE_ALIASES: Record<number, number> = {
  60005: ApiCode.ALREADY_INITIALIZED,
  40005: ApiCode.USERNAME_TAKEN,
}

/** 取错误码对应的兜底文案 */
export function messageForCode(code: number): string {
  const normalized = CODE_ALIASES[code] ?? code
  return CODE_MESSAGES[normalized] ?? '操作失败，请稍后再试'
}

/** 取错误码对应的规范化值（应用兼容别名） */
export function normalizeCode(code: number): number {
  return CODE_ALIASES[code] ?? code
}
