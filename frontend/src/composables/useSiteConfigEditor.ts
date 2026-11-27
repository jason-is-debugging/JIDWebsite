import { nextTick, ref, watch } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import {
  getDraftConfig,
  publishConfig,
  resetDraftConfig,
  saveDraftConfig,
} from '@/api/siteConfig'
import { useSiteConfigStore } from '@/stores/siteConfig'
import { ApiCode, ApiError } from '@/types/common'
import { normalizeCode } from '@/utils/error'
import {
  applyDraftToForm,
  buildSaveRequest,
  createEmptyFieldErrors,
  createEmptyForm,
  validateForm,
  type FieldErrors,
  type SiteConfigForm,
} from '@/utils/siteConfigForm'
import type { DraftSiteConfig } from '@/types/siteConfig'

/**
 * 站点配置页的草稿 / 发布流程
 *
 * 抽出来是因为这块逻辑自成一体 —— 加载、校验、保存、发布、重置、
 * 字段级错误映射、脏标记 —— 与页面布局无关。
 * 页面只负责渲染表单和绑定按钮。
 *
 * 表单数据的纯逻辑在 utils/siteConfigForm.ts，这里只管交互流程。
 */
export function useSiteConfigEditor() {
  const siteConfigStore = useSiteConfigStore()

  /** 加载中 */
  const loading = ref(true)
  /** 页面级错误 */
  const loadError = ref<string | null>(null)
  /** 配置尚未发布且无草稿 —— 全新部署的正常状态 */
  const notPublished = ref(false)
  /** 保存 / 发布 / 重置中的状态 */
  const saving = ref(false)
  const publishing = ref(false)
  const resetting = ref(false)
  /** 顶部汇总错误 */
  const saveError = ref('')

  /** 是否有未保存的修改 */
  const dirty = ref(false)

  /**
   * 正在应用草稿
   *
   * watch 的回调默认异步（flush: 'pre'），applyDraft 的赋值会触发下一轮 watch。
   * 不加这个标志位的话，初始加载完 dirty 就是 true，
   * 管理员什么都没改直接点别的菜单也会被拦下来问"有未保存的修改"
   */
  const applying = ref(false)

  const form = ref<SiteConfigForm>(createEmptyForm())
  const fieldErrors = ref<FieldErrors>(createEmptyFieldErrors())

  /** 后端返回的草稿元信息 */
  const draftMeta = ref<{ hasUnpublishedChanges: boolean; version: number }>({
    hasUnpublishedChanges: false,
    version: 0,
  })

  /** 加载草稿 —— 全新部署时会走"尚未发布"分支 */
  async function loadDraft(): Promise<void> {
    loading.value = true
    loadError.value = null
    try {
      const draft: DraftSiteConfig = await getDraftConfig()
      applyDraft(draft)
      notPublished.value = false
    } catch (err) {
      if (err instanceof ApiError) {
        const code = normalizeCode(err.code)
        // 10003 = 配置尚未发布且无草稿，全新部署的正常状态
        if (code === ApiCode.VALIDATION_FAILED) {
          notPublished.value = true
          applyDraft(createEmptyDraft())
        } else {
          loadError.value = err.message || '配置加载失败'
        }
      } else {
        loadError.value = '配置加载失败'
      }
    } finally {
      loading.value = false
    }
  }

  /** 用草稿数据填充表单 */
  function applyDraft(draft: DraftSiteConfig): void {
    applying.value = true
    form.value = applyDraftToForm(draft)
    draftMeta.value = {
      hasUnpublishedChanges: draft.hasUnpublishedChanges,
      version: draft.version,
    }
    dirty.value = false
    // 等 watch 的这一轮回调跑完再解除抑制，否则 dirty 又会被置回 true
    nextTick(() => {
      applying.value = false
    })
  }

  // 表单变化 → 标记为脏（应用草稿过程中不标记）
  watch(
    form,
    () => {
      if (applying.value) return
      dirty.value = true
    },
    { deep: true },
  )

  /** 页头提示：后端说有未发布修改，或本地有未保存修改 */
  function badgeText(): string {
    if (dirty.value) return '有未保存的修改'
    if (draftMeta.value.hasUnpublishedChanges) return '有未发布的修改'
    return ''
  }

  /**
   * 把后端返回的字段级错误映射到对应输入框
   *
   * `field` 是后端原始点号路径（契约 §1.2.1），**不转 camelCase**，
   * 所以这里必须用后端路径名来匹配，不能用前端的 camelCase 字段名
   */
  function applyServerFieldErrors(err: ApiError): void {
    if (!err.fieldErrors?.length) return
    const errors = fieldErrors.value
    for (const item of err.fieldErrors) {
      switch (item.field) {
        case 'site_name':
          errors.siteName = item.message
          break
        case 'slogan':
          errors.slogan = item.message
          break
        case 'seo_description':
          errors.seoDescription = item.message
          break
        case 'email':
          errors.email = item.message
          break
        case 'logo_url':
          errors.logoUrl = item.message
          break
        case 'avatar_url':
          errors.avatarUrl = item.message
          break
        case 'icp_number':
          errors.icpNumber = item.message
          break
        case 'footer_copyright':
          errors.footerCopyright = item.message
          break
        default:
          // 未识别的字段不硬塞进某个输入框 —— 顶部汇总已经带上了
          break
      }
    }
  }

  /** 保存草稿 —— 不影响前台 */
  async function handleSave(): Promise<void> {
    if (saving.value) return
    saveError.value = ''
    if (!validateForm(form.value, fieldErrors.value)) {
      saveError.value = '请先修正表单中的问题'
      return
    }

    saving.value = true
    try {
      const result = await saveDraftConfig(buildSaveRequest(form.value))
      draftMeta.value = {
        hasUnpublishedChanges: result.hasUnpublishedChanges,
        version: result.version,
      }
      dirty.value = false
      ElMessage.success('草稿已保存，发布后前台才会生效')
    } catch (err) {
      if (err instanceof ApiError) {
        saveError.value = err.message
        applyServerFieldErrors(err)
      } else {
        saveError.value = '保存失败，请稍后再试'
      }
    } finally {
      saving.value = false
    }
  }

  /** 发布 —— 前台立即生效 */
  async function handlePublish(): Promise<void> {
    if (publishing.value) return
    saveError.value = ''
    if (!validateForm(form.value, fieldErrors.value)) {
      saveError.value = '请先修正表单中的问题'
      return
    }

    publishing.value = true
    /** 草稿是否已保存成功 —— 决定失败提示怎么说 */
    let draftSaved = false
    try {
      // 先保存草稿再发布，保证发布的是当前表单内容
      const saved = await saveDraftConfig(buildSaveRequest(form.value))
      draftSaved = true
      draftMeta.value = {
        hasUnpublishedChanges: saved.hasUnpublishedChanges,
        version: saved.version,
      }
      await publishConfig()
      // 发布成功后刷新前台配置
      await siteConfigStore.refresh()
      dirty.value = false
      ElMessage.success('已发布，前台立即生效')
      await loadDraft()
    } catch (err) {
      const message = err instanceof ApiError ? err.message : '发布失败，请稍后再试'
      // 草稿已写入但发布失败 —— 必须说清楚，否则管理员以为没保存
      saveError.value = draftSaved ? `草稿已保存，但发布失败：${message}` : message
      if (err instanceof ApiError) applyServerFieldErrors(err)
    } finally {
      publishing.value = false
    }
  }

  /** 放弃草稿 —— 危险操作，二次确认 */
  async function handleReset(): Promise<void> {
    if (resetting.value) return
    try {
      await ElMessageBox.confirm(
        '确定要放弃当前草稿吗？草稿中的所有修改都会丢失，恢复为已发布版本的内容。此操作不可撤销。',
        '放弃草稿',
        { type: 'warning', confirmButtonText: '放弃草稿', cancelButtonText: '取消' },
      )
    } catch {
      return
    }

    resetting.value = true
    try {
      await resetDraftConfig()
      await loadDraft()
      ElMessage.success('已放弃草稿，恢复为已发布版本')
    } catch (err) {
      saveError.value = err instanceof ApiError ? err.message : '放弃草稿失败'
    } finally {
      resetting.value = false
    }
  }

  /** 离开页面时提醒未保存的修改 */
  async function confirmLeave(): Promise<boolean> {
    if (!dirty.value) return true
    try {
      await ElMessageBox.confirm('有未保存的修改，确定要离开吗？', '未保存的修改', {
        type: 'warning',
        confirmButtonText: '离开',
        cancelButtonText: '继续编辑',
      })
      return true
    } catch {
      return false
    }
  }

  return {
    // 状态
    loading,
    loadError,
    notPublished,
    saving,
    publishing,
    resetting,
    saveError,
    dirty,
    form,
    fieldErrors,
    // 方法
    loadDraft,
    badgeText,
    handleSave,
    handlePublish,
    handleReset,
    confirmLeave,
  }
}

/** 全新部署时的空草稿 —— 字段与后端 DraftSiteConfig 一致 */
function createEmptyDraft(): DraftSiteConfig {
  return {
    version: 0,
    status: 'draft',
    source: 'published',
    publishedAt: null,
    updatedAt: '',
    hasUnpublishedChanges: false,
    siteName: '',
    logoUrl: null,
    avatarUrl: null,
    slogan: null,
    seoDescription: null,
    footerCopyright: null,
    icpNumber: null,
    aboutMd: null,
    email: null,
    socialLinks: [],
    home: { showBlog: true, showDrive: true, blogCount: 5, driveCount: 5 },
  }
}
