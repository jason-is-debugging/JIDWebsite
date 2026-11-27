import { http } from '@/api/client'
import { USE_MOCK } from '@/mocks'
import { getMockSetupState, getMockToken, setMockToken } from '@/api/setup'
import type {
  CurrentAdminResponse,
  HealthResponse,
  LoginRequest,
  LoginResponse,
  LogoutResponse,
} from '@/types/auth'
import { ApiCode, ApiError } from '@/types/common'

/**
 * 会话相关接口
 *
 * 初始化相关接口在 api/setup.ts，不在这里
 */

/** mock 延迟，让加载态能被看到 */
function delay<T>(value: T, ms = 240): Promise<T> {
  return new Promise((resolve) => {
    window.setTimeout(() => resolve(value), ms)
  })
}

/** GET /api/health —— 健康检查 */
export async function getHealth(): Promise<HealthResponse> {
  return http.get<never, HealthResponse>('/health')
}

/** POST /api/auth/login —— 管理员登录 */
export async function login(req: LoginRequest): Promise<LoginResponse> {
  if (USE_MOCK) {
    const setup = getMockSetupState()
    if (!setup.initialized) {
      throw new ApiError(ApiCode.NOT_INITIALIZED, '站点尚未初始化，请先完成初始化')
    }
    // mock 下只校验用户名，密码固定
    if (req.username !== setup.adminUsername) {
      throw new ApiError(ApiCode.INVALID_CREDENTIALS, '用户名或密码错误')
    }
    setMockToken('mock-token')
    const now = new Date().toISOString()
    return delay({
      token: 'mock-token',
      expiresAt: new Date(Date.now() + 7 * 86400_000).toISOString(),
      admin: {
        id: 1,
        username: req.username,
        role: 'admin' as const,
        createdAt: now,
      },
    })
  }
  return http.post<never, LoginResponse>('/auth/login', req)
}

/** POST /api/auth/logout —— 登出，使当前会话失效 */
export async function logout(): Promise<LogoutResponse> {
  if (USE_MOCK) {
    setMockToken('')
    return delay({ loggedOut: true })
  }
  return http.post<never, LogoutResponse>('/auth/logout')
}

/** GET /api/auth/me —— 获取当前登录管理员信息 */
export async function getCurrentAdmin(): Promise<CurrentAdminResponse> {
  if (USE_MOCK) {
    if (!getMockToken()) {
      throw new ApiError(ApiCode.UNAUTHENTICATED, '登录状态已失效，请重新登录')
    }
    const now = new Date().toISOString()
    return delay({
      id: 1,
      username: getMockSetupState().adminUsername ?? 'admin',
      role: 'admin' as const,
      createdAt: now,
      session: {
        expiresAt: new Date(Date.now() + 7 * 86400_000).toISOString(),
        createdAt: now,
        lastUsedAt: now,
        ipAddress: '127.0.0.1',
        userAgent: 'mock',
      },
    })
  }
  return http.get<never, CurrentAdminResponse>('/auth/me')
}
