import { defineStore } from 'pinia'
import { ref } from 'vue'
import { getAdminCategories, getAdminTags } from '@/api/blogAdmin'
import type { CategoryAdmin, TagAdmin } from '@/types/blog'

/**
 * 后台博客的分类 / 标签字典
 *
 * 只放**字典快照**这一件事。
 *
 * ⚠️ **为什么进 store**：文章列表的筛选器、文章编辑器的下拉框、
 *    分类 / 标签管理页 —— 四个消费者需要同一份数据。
 *    组件 props 链会跨 2~3 层，不现实。
 *
 * ⚠️ **为什么管理页不读它**：管理页要做增删改，缓存会过期。
 *    管理页**直接请求** + 改完后调 `refresh()` 同步 store。
 */
export const useBlogAdminStore = defineStore('blogAdmin', () => {
  /** 后台分类字典（含 articleCountAll 与 sortOrder） */
  const categories = ref<CategoryAdmin[]>([])
  /** 后台标签字典（含 articleCountAll） */
  const tags = ref<TagAdmin[]>([])

  /** 字典是否已加载 —— 避免重复请求 */
  const loaded = ref(false)

  /**
   * 加载字典
   *
   * ⚠️ **失败不抛** —— 字典是辅助信息，加载失败不该让页面崩。
   *    页面自己决定要不要提示。
   */
  async function refresh(): Promise<void> {
    const [catRes, tagRes] = await Promise.all([
      getAdminCategories().catch(() => [] as CategoryAdmin[]),
      getAdminTags().catch(() => [] as TagAdmin[]),
    ])
    categories.value = catRes
    tags.value = tagRes
    loaded.value = true
  }

  /** 首次加载 —— 已加载过就跳过 */
  async function ensureLoaded(): Promise<void> {
    if (loaded.value) return
    await refresh()
  }

  /** 清空 —— 登出时调用 */
  function reset(): void {
    categories.value = []
    tags.value = []
    loaded.value = false
  }

  return { categories, tags, loaded, refresh, ensureLoaded, reset }
})
