import { computed, ref, shallowRef, type ComputedRef, type Ref, type ShallowRef } from 'vue'

/**
 * 异步请求的统一三态封装
 *
 * 阶段一有 3 处需要「加载 / 空 / 错误」三态：
 * 站点配置加载、关于页正文、后台草稿加载。
 * 这三处的状态逻辑完全一样，抽出来避免各页面各写一遍。
 *
 * **不做**的事：
 * - 不做自动重试 —— 重试策略各页面不同（有的要重新拉数据，有的只是刷新显示）
 * - 不做请求竞态处理 —— 切换筛选条件时的竞态由调用方自己用序号丢弃过期响应
 */

/** 三态状态机 */
export type AsyncStatus = 'idle' | 'loading' | 'success' | 'empty' | 'error'

/** 骨架延迟 —— 超过这个时间才显示骨架，避免快速响应时闪一下 */
const SKELETON_DELAY_MS = 400

export interface AsyncStateOptions<T> {
  /**
   * 判定「空」的函数
   * 不传则认为任何成功响应都非空
   */
  isEmpty?: (data: T) => boolean
  /** 错误转文案 */
  toMessage?: (error: unknown) => string
}

export interface AsyncState<T> {
  /** 当前状态 */
  status: Ref<AsyncStatus>
  /** 数据 */
  data: ShallowRef<T | null>
  /** 错误文案 */
  error: Ref<string | null>
  /** 是否处于加载中 */
  loading: ComputedRef<boolean>
  /** 是否为空 */
  empty: ComputedRef<boolean>
  /** 是否出错 */
  failed: ComputedRef<boolean>
  /** 是否已经拿到过数据（区分「首次加载」与「后续刷新」） */
  loaded: ComputedRef<boolean>
  /** 执行一次请求 */
  run: (task: () => Promise<T>) => Promise<T | null>
  /** 重置到初始状态 */
  reset: () => void
}

/**
 * 创建异步三态状态
 *
 * @example
 * const state = useAsyncState<PublicSiteConfig>({
 *   isEmpty: (data) => !data,
 * })
 * onMounted(() => state.run(() => getPublishedConfig()))
 */
export function useAsyncState<T>(
  options: AsyncStateOptions<T> = {},
): AsyncState<T> {
  const status = ref<AsyncStatus>('idle')
  const data = shallowRef<T | null>(null)
  const error = ref<string | null>(null)

  /** 骨架延迟计时器 */
  let skeletonTimer: number | undefined

  /** 请求序号 —— 用于丢弃过期响应 */
  let requestId = 0

  function clearTimer(): void {
    if (skeletonTimer !== undefined) {
      window.clearTimeout(skeletonTimer)
      skeletonTimer = undefined
    }
  }

  async function run(task: () => Promise<T>): Promise<T | null> {
    const currentId = ++requestId
    status.value = 'loading'
    error.value = null

    // 超过 400ms 才切到「显示骨架」，快速响应时不闪骨架
    clearTimer()
    skeletonTimer = window.setTimeout(() => {
      if (currentId === requestId && status.value === 'loading') {
        status.value = 'loading'
      }
    }, SKELETON_DELAY_MS)

    try {
      const result = await task()
      // 过期响应直接丢弃，不改状态
      if (currentId !== requestId) return null

      clearTimer()
      data.value = result
      const isEmpty = options.isEmpty ? options.isEmpty(result) : false
      status.value = isEmpty ? 'empty' : 'success'
      return result
    } catch (err) {
      if (currentId !== requestId) return null

      clearTimer()
      error.value = options.toMessage
        ? options.toMessage(err)
        : err instanceof Error
          ? err.message
          : '加载失败'
      status.value = 'error'
      return null
    }
  }

  function reset(): void {
    requestId += 1
    clearTimer()
    status.value = 'idle'
    data.value = null
    error.value = null
  }

  return {
    status,
    data,
    error,
    loading: computed(() => status.value === 'loading'),
    empty: computed(() => status.value === 'empty'),
    failed: computed(() => status.value === 'error'),
    loaded: computed(() => status.value === 'success' || status.value === 'empty'),
    run,
    reset,
  }
}
