import { http } from '@/api/client'
import { DEV_MOCK } from '@/mocks'
import type { SetupAdminRequest, SetupAdminResponse, SetupStatusResponse } from '@/types/auth'
import { ApiCode, ApiError } from '@/types/common'

/**
 * 站点初始化相关接口
 *
 * 与登录接口分开：初始化是「一次性」操作，登录是「每次会话」操作，
 * 混在一个文件里看不出这个区别
 */

/** mock 模式的初始化状态 */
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

/** GET /api/setup/status —— 查询站点是否已初始化 */
export async function getSetupStatus(): Promise<SetupStatusResponse> {
  if (DEV_MOCK) {
    return delay({
      initialized: mockState.initialized,
      // mock 下始终允许 Web 初始化，方便走通初始化流程
      webSetupAvailable: !mockState.initialized,
      adminUsername: mockState.adminUsername,
    })
  }
  return http.get<never, SetupStatusResponse>('/setup/status')
}

/** POST /api/setup/admin —— 创建第一个管理员（只能成功一次） */
export async function createAdmin(req: SetupAdminRequest): Promise<SetupAdminResponse> {
  if (DEV_MOCK) {
    if (mockState.initialized) {
      throw new ApiError(ApiCode.ALREADY_INITIALIZED, '站点已完成初始化，无法重复执行')
    }
    if (req.password !== req.passwordConfirm) {
      throw new ApiError(ApiCode.VALIDATION_FAILED, '两次输入的密码不一致')
    }
    mockState.initialized = true
    mockState.adminUsername = req.username
    mockState.token = 'mock-token'
    const now = new Date().toISOString()
    return delay({
      id: 1,
      username: req.username,
      createdAt: now,
      token: mockState.token,
      expiresAt: new Date(Date.now() + 7 * 86400_000).toISOString(),
    })
  }
  return http.post<never, SetupAdminResponse>('/setup/admin', req)
}

/**
 * mock 模式下让登录接口能读到初始化状态
 *
 * 真实后端下登录接口自己知道站点是否初始化，不需要这个桥
 */
export function getMockSetupState(): { initialized: boolean; adminUsername: string | null } {
  return { initialized: mockState.initialized, adminUsername: mockState.adminUsername }
}

/** mock 模式下共享 token */
export function getMockToken(): string {
  return mockState.token
}

/** mock 模式下设置 token */
export function setMockToken(token: string): void {
  mockState.token = token
}
