import { ref, shallowRef, type Ref } from 'vue'
import { ApiError } from '@/types/common'
import { messageForCode, normalizeCode } from '@/utils/error'

/**
 * 三态请求状态封装
 *
 * 把「加载中 / 有数据 / 空 / 错误」四件事收敛到一个对象里，
 * 页面直接绑到 StateBlock 上就行
 */
export interface AsyncState<T> {
  /** 数据 */
  data: Ref<T | null>
  /** 是否正在加载 */
  loading: Ref<boolean>
  /** 错误信息，null 表示没有错误 */
  error: Ref<string | null>
  /** 是否为空数据 */
  isEmpty: Ref<boolean>
  /** 重新加载 */
  reload: () => Promise<void>
}

/**
 * 包装一个异步数据请求
 * @param fetcher 取数函数
 * @param isEmpty 判定空数据的函数，默认 null 与空数组算空
 */
export function useAsyncState<T>(
  fetcher: () => Promise<T>,
  isEmpty: (data: T) => boolean = (data) => {
    if (data === null || data === undefined) return true
    if (Array.isArray(data)) return data.length === 0
    return false
  },
): AsyncState<T> {
  const data = shallowRef<T | null>(null) as Ref<T | null>
  const loading = ref(false)
  const error = ref<string | null>(null)
  const empty = ref(false)

  /** 请求序号：只有最新一次请求的结果被采纳，避免竞态显示错乱 */
  let requestSeq = 0

  async function load(): Promise<void> {
    const seq = ++requestSeq
    loading.value = true
    error.value = null

    try {
      const result = await fetcher()
      // 过期响应丢弃
      if (seq !== requestSeq) return
      data.value = result
      empty.value = isEmpty(result)
    } catch (err) {
      if (seq !== requestSeq) return
      empty.value = false
      if (err instanceof ApiError) {
        error.value = err.message || messageForCode(normalizeCode(err.code))
      } else {
        error.value = '加载失败，请稍后再试'
      }
    } finally {
      if (seq === requestSeq) loading.value = false
    }
  }

  return {
    data,
    loading,
    error,
    isEmpty: empty,
    reload: load,
  }
}
