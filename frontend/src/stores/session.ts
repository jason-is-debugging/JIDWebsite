import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { getCurrentAdmin, login as loginApi, logout as logoutApi } from '@/api/auth'
import { ApiCode, ApiError } from '@/types/common'
import { clearRedirect, readToken, writeToken } from '@/api/token'
import { normalizeCode } from '@/utils/error'
import type { AdminProfile } from '@/types/auth'

/** 会话状态三态 */
export type SessionStatus = 'unknown' | 'authenticated' | 'anonymous'

/**
 * 会话 store —— 唯一的跨页面共享状态
 *
 * 后台所有页面都依赖「是否已登录」，所以只有这一份会话状态进全局 store
 */
export const useSessionStore = defineStore('session', () => {
  const admin = ref<AdminProfile | null>(null)
  const token = ref<string | null>(readToken())
  const expiresAt = ref<string | null>(null)
  const status = ref<SessionStatus>('unknown')

  const isAuthenticated = computed(() => status.value === 'authenticated')

  /** 写入会话状态 */
  function setSession(newToken: string, profile: AdminProfile, newExpiresAt?: string): void {
    token.value = newToken
    writeToken(newToken)
    admin.value = profile
    expiresAt.value = newExpiresAt ?? null
    status.value = 'authenticated'
  }

  /** 清空本地会话状态 */
  function clearSession(): void {
    token.value = null
    expiresAt.value = null
    admin.value = null
    writeToken(null)
    status.value = 'anonymous'
  }

  /**
   * 登录
   * 失败时抛 ApiError，由调用方（LoginView）展示具体文案
   */
  async function login(username: string, password: string): Promise<void> {
    const result = await loginApi({ username, password })
    setSession(result.token, result.admin, result.expiresAt)
  }

  /**
   * 恢复登录态
   * 刷新页面后用 token 换取当前管理员信息
   */
  async function restore(): Promise<boolean> {
    // 已经确认过状态就不重复请求
    if (status.value !== 'unknown') return isAuthenticated.value

    try {
      const result = await getCurrentAdmin()
      admin.value = {
        id: result.id,
        username: result.username,
        role: result.role,
        createdAt: result.createdAt,
      }
      expiresAt.value = result.session.expiresAt
      status.value = 'authenticated'
      return true
    } catch (err) {
      // 只有会话失效类错误才清 token；网络故障不清，保留下次重试的机会
      if (err instanceof ApiError) {
        const code = normalizeCode(err.code)
        if (
          code === ApiCode.UNAUTHENTICATED ||
          code === ApiCode.SESSION_EXPIRED ||
          code === ApiCode.TOKEN_INVALID
        ) {
          clearSession()
        }
      }
      status.value = 'anonymous'
      return false
    }
  }

  /**
   * 登出
   * 必须调后端接口使会话失效；接口失败也要清本地状态并跳转，不能把用户卡在后台
   */
  async function logout(): Promise<void> {
    try {
      await logoutApi()
    } catch {
      // 后端登出失败（可能 token 已失效）也要清本地状态
    } finally {
      clearSession()
      clearRedirect()
    }
  }

  return {
    admin,
    token,
    expiresAt,
    status,
    isAuthenticated,
    setSession,
    clearSession,
    login,
    restore,
    logout,
  }
})
