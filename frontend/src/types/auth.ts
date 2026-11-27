import type { Role } from './enums'

/** 管理员账号信息 —— 契约 §3.4.1 */
export interface AdminProfile {
  id: number
  username: string
  role: Role
  created_at: string
}

/** 当前会话信息 —— 契约 §3.4.3 */
export interface SessionInfo {
  expires_at: string
  created_at: string
  last_used_at: string
  ip_address: string | null
  user_agent: string | null
}

/** GET /api/auth/me 响应 */
export interface CurrentAdminResponse extends AdminProfile {
  session: SessionInfo
}

/** POST /api/auth/login 请求 */
export interface LoginRequest {
  username: string
  password: string
}

/** POST /api/auth/login 响应 */
export interface LoginResponse {
  token: string
  expires_at: string
  admin: AdminProfile
}

/** POST /api/auth/logout 响应 */
export interface LogoutResponse {
  logged_out: boolean
}

/** POST /api/setup/admin 请求 —— 契约 §3.3.2 */
export interface SetupAdminRequest {
  username: string
  password: string
  password_confirm: string
}

/** POST /api/setup/admin 响应 —— 契约 §3.3.2，含 token，初始化后直接自动登录 */
export interface SetupAdminResponse {
  id: number
  username: string
  created_at: string
  token: string
  expires_at: string
}

/** GET /api/setup/status 响应 —— 契约 §3.3.1 */
export interface SetupStatusResponse {
  initialized: boolean
  web_setup_available: boolean
  admin_username: string | null
}

/** GET /api/health 响应 —— 契约 §3.2.1 */
export interface HealthResponse {
  status: 'ok' | 'degraded' | 'down'
  version: string
  uptime_seconds: number
  database: {
    connected: boolean
    latency_ms: number
  }
  initialized: boolean
  server_time: string
}
