import { defineStore } from 'pinia'
import { computed, ref } from 'vue'
import { getSetupStatus } from '@/api/setup'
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
  /** 查询失败 —— 与「还没查」区分开 */
  const failed = ref(false)
  /** 加载中的 promise 缓存，保证并发调用复用同一个请求 */
  let pending: Promise<SetupStatusResponse | null> | null = null

  /**
   * 是否应该显示「初始化站点」入口
   *
   * 三种状态要分开看（审计 G-10）：
   * - 还没查完 → **不显示**（避免闪一下再消失）
   * - 查到了且 webSetupAvailable → 显示
   * - 查失败 → 显示（站点可能真的没初始化，保守让用户能进去）
   */
  const showSetupEntry = computed(() => {
    if (failed.value) return true
    return status.value?.webSetupAvailable === true
  })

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
        failed.value = false
        return result
      } catch {
        // 查不到状态时保守处理：认为已初始化，避免把用户锁在初始化页
        status.value = null
        failed.value = true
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
      webSetupAvailable: false,
      adminUsername: username ?? status.value?.adminUsername ?? null,
    }
    failed.value = false
    checked.value = true
  }

  return { status, checked, failed, showSetupEntry, check, markInitialized }
})
