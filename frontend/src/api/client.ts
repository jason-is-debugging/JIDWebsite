import axios, { AxiosError, type AxiosInstance } from 'axios'
import { ApiCode, ApiError } from '@/types/common'
import {
  HTTP_STATUS_FALLBACK,
  SESSION_EXPIRED_CODES,
  isPublicPath,
  parseEnvelope,
  readToken,
  redirectToLogin,
} from '@/api/token'

/**
 * 全站唯一的 axios 实例
 * - baseURL 固定为 /api，与契约 §1.1 一致
 * - withCredentials 打开 Cookie 通道（契约 §1.3 主通道）
 * - 响应拦截器统一解包、归一错误、处理 401
 */
export const http: AxiosInstance = axios.create({
  baseURL: import.meta.env.VITE_API_BASE_URL ?? '/api',
  withCredentials: true,
  timeout: 15000,
})

/** 401 跳转标志位，防止多个并发请求同时触发重复跳转 */
let redirecting = false

http.interceptors.request.use((config) => {
  const token = readToken()
  // 无 token 时不注入该头，避免后端收到空的 Bearer
  if (token) {
    config.headers.set('Authorization', `Bearer ${token}`)
  }
  return config
})

http.interceptors.response.use(
  (response) => {
    const envelope = parseEnvelope(response.data)
    // 不是契约格式的响应（如文件流）直接透传
    if (!envelope) return response.data

    if (envelope.code === ApiCode.OK) {
      return envelope.data
    }

    throw new ApiError(envelope.code, envelope.message, envelope.request_id)
  },
  (error: AxiosError<unknown>) => {
    const status = error.response?.status ?? 0
    const envelope = parseEnvelope(error.response?.data)
    const code = envelope?.code ?? HTTP_STATUS_FALLBACK[status] ?? ApiCode.INTERNAL_ERROR
    const message = envelope?.message || '请求失败，请稍后再试'
    const requestId = envelope?.request_id

    // 会话失效：跳登录页并记录原始目标地址
    // 访客端公开接口的 401 属异常情况，只提示不跳转
    const isSessionExpired = SESSION_EXPIRED_CODES.includes(code)
    if (isSessionExpired && !isPublicPath(error.config?.url ?? '')) {
      if (!redirecting) {
        redirecting = true
        redirectToLogin(`${window.location.pathname}${window.location.search}`)
      }
    }

    return Promise.reject(new ApiError(code, message, requestId))
  },
)

/** 401 跳转完成后重置标志位，允许下一次会话失效再次跳转 */
export function resetRedirectFlag(): void {
  redirecting = false
}
