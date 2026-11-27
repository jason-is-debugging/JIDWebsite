import { defineStore } from 'pinia'
import { ref } from 'vue'
import { getSetupStatus } from '@/api/auth'
import type { SetupStatusResponse } from '@/types/auth'

/**
 * 站点初始化状态 store
 *
 * 初始化状态是全局分流依据（未初始化 → 后台路由导向初始化页），
 * 所以进全局 store，且 check() 必须幂等
 */
export const useSetupStore = defineStore('setup', () => {
  const status = ref<SetupStatusResponse | null>(null)
  const checked = ref(false)
  /** 加载中的 promise 缓存，保证并发调用复用同一个请求 */
  let pending: Promise<SetupStatusResponse | null> | null = null

  /**
   * 查询初始化状态
   * 幂等：已查过就直接返回，不重复打接口
   */
  async function check(): Promise<SetupStatusResponse | null> {
    if (checked.value) return status.value
    if (pending) return pending

    pending = (async () => {
      try {
        const result = await getSetupStatus()
        status.value = result
        return result
      } catch {
        // 查不到状态时保守处理：认为已初始化，避免把用户锁在初始化页
        status.value = null
        return null
      } finally {
        checked.value = true
        pending = null
      }
    })()

    return pending
  }

  /** 初始化成功后标记为已初始化 —— 初始化页提交成功后调用 */
  function markInitialized(username?: string): void {
    status.value = {
      initialized: true,
      web_setup_available: false,
      admin_username: username ?? status.value?.admin_username ?? null,
    }
    checked.value = true
  }

  return { status, checked, check, markInitialized }
})
