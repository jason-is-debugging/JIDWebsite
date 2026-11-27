import { http } from '@/api/client'
import { USE_MOCK } from '@/mocks'
import type {
  CurrentAdminResponse,
  HealthResponse,
  LoginRequest,
  LoginResponse,
  LogoutResponse,
  SetupAdminRequest,
  SetupAdminResponse,
  SetupStatusResponse,
} from '@/types/auth'
import { ApiCode, ApiError } from '@/types/common'

/**
 * mock 模式的会话状态
 * 只存在内存里，刷新页面即失效 —— 与真实行为一致
 */
const mockState = {
  initialized: false,
  adminUsername: '' as string | null,
  token: '' as string,
}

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

/** GET /api/setup/status —— 查询站点是否已初始化 */
export async function getSetupStatus(): Promise<SetupStatusResponse> {
  if (USE_MOCK) {
    return delay({
      initialized: mockState.initialized,
      // mock 下始终允许 Web 初始化，方便走通初始化流程
      web_setup_available: !mockState.initialized,
      admin_username: mockState.adminUsername,
    })
  }
  return http.get<never, SetupStatusResponse>('/setup/status')
}

/** POST /api/setup/admin —— 创建第一个管理员 */
export async function createAdmin(req: SetupAdminRequest): Promise<SetupAdminResponse> {
  if (USE_MOCK) {
    if (mockState.initialized) {
      throw new ApiError(ApiCode.ALREADY_INITIALIZED, '站点已完成初始化，无法重复执行')
    }
    if (req.password !== req.password_confirm) {
      throw new ApiError(ApiCode.VALIDATION_FAILED, '两次输入的密码不一致')
    }
    mockState.initialized = true
    mockState.adminUsername = req.username
    mockState.token = 'mock-token'
    return delay({
      id: 1,
      username: req.username,
      created_at: new Date().toISOString(),
      token: mockState.token,
      expires_at: new Date(Date.now() + 7 * 86400_000).toISOString(),
    })
  }
  return http.post<never, SetupAdminResponse>('/setup/admin', req)
}

/** POST /api/auth/login —— 管理员登录 */
export async function login(req: LoginRequest): Promise<LoginResponse> {
  if (USE_MOCK) {
    if (!mockState.initialized) {
      throw new ApiError(ApiCode.NOT_INITIALIZED, '站点尚未初始化，请先完成初始化')
    }
    // mock 下只校验用户名，密码固定为 mock 密码
    if (req.username !== mockState.adminUsername) {
      throw new ApiError(ApiCode.INVALID_CREDENTIALS, '用户名或密码错误')
    }
    mockState.token = 'mock-token'
    return delay({
      token: mockState.token,
      expires_at: new Date(Date.now() + 7 * 86400_000).toISOString(),
      admin: {
        id: 1,
        username: mockState.adminUsername ?? req.username,
        role: 'admin' as const,
        created_at: new Date().toISOString(),
      },
    })
  }
  return http.post<never, LoginResponse>('/auth/login', req)
}

/** POST /api/auth/logout —— 登出，使当前会话失效 */
export async function logout(): Promise<LogoutResponse> {
  if (USE_MOCK) {
    mockState.token = ''
    return delay({ logged_out: true })
  }
  return http.post<never, LogoutResponse>('/auth/logout')
}

/** GET /api/auth/me —— 获取当前登录管理员信息 */
export async function getCurrentAdmin(): Promise<CurrentAdminResponse> {
  if (USE_MOCK) {
    if (!mockState.token) {
      throw new ApiError(ApiCode.UNAUTHENTICATED, '登录状态已失效，请重新登录')
    }
    const now = new Date().toISOString()
    return delay({
      id: 1,
      username: mockState.adminUsername ?? 'admin',
      role: 'admin' as const,
      created_at: now,
      session: {
        expires_at: new Date(Date.now() + 7 * 86400_000).toISOString(),
        created_at: now,
        last_used_at: now,
        ip_address: '127.0.0.1',
        user_agent: 'mock',
      },
    })
  }
  return http.get<never, CurrentAdminResponse>('/auth/me')
}
