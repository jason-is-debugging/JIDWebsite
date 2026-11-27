import { defineStore } from 'pinia'
import { ref } from 'vue'
import { getPublishedConfig } from '@/api/siteConfig'
import { ApiCode, ApiError } from '@/types/common'
import { normalizeCode } from '@/utils/error'
import type { PublicSiteConfig } from '@/types/siteConfig'

/**
 * 已发布站点配置 store
 *
 * 前台多处（Hero、导航、页脚、关于页、首页）都要用同一份配置，
 * 所以进全局 store。首页 / 关于页只读，不在这里发请求
 */
export const useSiteConfigStore = defineStore('siteConfig', () => {
  const config = ref<PublicSiteConfig | null>(null)
  const loaded = ref(false)
  /**
   * 配置尚未发布（404 + code 10003）
   * 这是全新部署的正常状态，不是错误，需要单独标志位与「真的失败」区分
   */
  const notPublished = ref(false)
  /** 加载失败时的提示文案 */
  const loadError = ref<string | null>(null)

  /** 加载中的 promise 缓存：多个组件同时触发时复用同一个请求 */
  let loadingPromise: Promise<void> | null = null

  /** 站点名，配置未就绪时降级为默认文案 */
  const siteName = ref('我的站点')

  async function loadPublished(): Promise<void> {
    // 已经加载过就不重复请求
    if (loaded.value) return
    if (loadingPromise) return loadingPromise

    loadingPromise = (async () => {
      try {
        const result = await getPublishedConfig()
        config.value = result
        siteName.value = result.site_name || '我的站点'
        notPublished.value = false
        loadError.value = null
      } catch (err) {
        if (err instanceof ApiError) {
          const code = normalizeCode(err.code)
          // 10003 = 配置尚未发布，全新部署的正常状态
          if (code === ApiCode.VALIDATION_FAILED) {
            notPublished.value = true
            config.value = null
            loadError.value = null
          } else {
            loadError.value = err.message || '站点配置加载失败'
          }
        } else {
          loadError.value = '站点配置加载失败'
        }
      } finally {
        loaded.value = true
        loadingPromise = null
      }
    })()

    return loadingPromise
  }

  /** 重新拉取已发布配置 —— 发布草稿成功后调用，前台立即生效 */
  async function refresh(): Promise<void> {
    loaded.value = false
    await loadPublished()
  }

  return {
    config,
    loaded,
    notPublished,
    loadError,
    siteName,
    loadPublished,
    refresh,
  }
})
