import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { createArticle, getAdminArticle, updateArticle } from '@/api/blogAdmin'
import { ApiCode, ApiError } from '@/types/common'
import type { ArticleAdminDetail, UpdateArticleRequest } from '@/types/blog'
import type { CoverWarning, Visibility } from '@/types/enums'

/** 自动保存的静默期 —— 停止输入 30 秒 */
export const AUTOSAVE_DELAY_MS = 30_000

/** 保存状态 —— 对应需求 §3.1.1 的判定表 */
export type SaveState = 'idle' | 'dirty' | 'saving' | 'saved' | 'conflict' | 'error'

/** 元信息表单的模型 */
export interface ArticleFormModel {
  title: string
  slug: string
  summary: string
  coverNodeId: number | null
  coverUrl: string | null
  categoryId: number | null
  tagIds: number[]
  visibility: Visibility
  isTop: boolean
}

/** 新建时的空表单 */
export function emptyArticleForm(): ArticleFormModel {
  return {
    title: '',
    slug: '',
    summary: '',
    coverNodeId: null,
    coverUrl: null,
    categoryId: null,
    tagIds: [],
    visibility: 'draft',
    isTop: false,
  }
}

/** 后台详情 → 表单模型 */
function toFormModel(detail: ArticleAdminDetail): ArticleFormModel {
  return {
    title: detail.title,
    slug: detail.slug,
    summary: detail.summary,
    coverNodeId: detail.coverNodeId,
    coverUrl: detail.coverExternalUrl,
    categoryId: detail.categoryId,
    tagIds: detail.tags.map((t) => t.id),
    visibility: detail.visibility,
    isTop: detail.isTop,
  }
}

/**
 * 文章编辑器的状态与保存逻辑
 *
 * ## 为什么是 composable 而不是 store
 *
 * 编辑器状态**离开页面就该销毁** —— 进 store 意味着离开页面时要手动清理，
 * 否则下次进来会看到上次的缓冲（最容易出 bug 的地方）。
 *
 * ## 三个保存机制写同一个位置
 *
 * 定时 / 失焦 / 手动保存 —— **后写的覆盖先写的**（需求 §3.1.1）。
 * 失焦保存要**串行化**：有请求在飞时先等它结束再发。
 */
export function useArticleEditor() {
  /** 文章 id。`null` = 新建 */
  const articleId = ref<number | null>(null)
  /** 元信息表单模型 */
  const form = ref<ArticleFormModel>(emptyArticleForm())
  /** 正文 */
  const contentMd = ref('')
  /** 当前版本号。新建时为 0 */
  const revision = ref(0)
  /** 封面异常提示 */
  const coverWarning = ref<CoverWarning>(null)
  /** 加载中 */
  const loading = ref(false)
  /** 加载错误 */
  const loadError = ref('')
  /** 保存状态 */
  const saveState = ref<SaveState>('idle')
  /** 是否处于冲突状态 */
  const conflicted = ref(false)
  /** 冲突时服务端当前的版本号 */
  const conflictRevision = ref<number | null>(null)
  /** 保存错误文案 */
  const saveError = ref('')

/**
 * 本地内容版本号 —— 用于判定「已保存」
 *
 * ⚠️ **用计数器而不是比较字符串** —— 长正文每次比较都是 O(n)。
 *    这不是提前优化，是「用对数据结构」。
 *
 * ⚠️ **必须是 `ref` 不是普通 `let`** —— `dirty` 是 `computed`，
 *    依赖的是响应式数据。普通 `let` 变量 Vue 追踪不到，
 *    `dirty` 会永远停在 false（「有未保存的修改」永远不显示）。
 */
const localVersion = ref(0)
/** 最近一次成功保存时对应的 localVersion */
const savedVersion = ref(0)

/** 是否有未保存的修改 */
const dirty = computed(() => localVersion.value > savedVersion.value)

  /** 自动保存计时器 */
  let autosaveTimer: number | undefined
  /** 在飞请求的 promise —— 失焦保存要等它结束 */
  let inflight: Promise<void> | null = null

  /** 是否抑制正文 watch —— 加载 / 载入最新期间为 true */
  let suppressContentWatch = false

  /**
   * 记录内容变化 —— 每次改内容 localVersion +1
   *
   * ⚠️ **页面也可以直接调 `markDirty()`** —— 但正文本身走 `watch` 自动标记，
   *    两边都在时用 `markDirty` 不会重复计数（`watch` 只在值真的变了时触发）。
   */
  function markDirty(): void {
    localVersion.value += 1
    if (saveState.value !== 'saving' && saveState.value !== 'conflict') {
      saveState.value = 'dirty'
    }
    scheduleAutosave()
  }

  /**
   * 正文变化 → 自动标记 dirty
   *
   * ⚠️ **为什么要 watch 而不是只靠页面调 `markDirty()`** ——
   *    「未保存的修改」是**内容的事实**，不是页面的记账。
   *    页面改了正文却忘了标记 → 用户看到「已保存」→ 关页面 → **丢稿**。
   *    让 composable 自己盯着内容，事实就不可能被漏记。
   *
   * ⚠️ **`flush: 'sync'`** —— 默认的 `'post'`（DOM 更新后）触发太晚了：
   *    用户改完正文立刻点保存，`watch` 还没跑，保存快照记的是旧版本号，
   *    保存完 `watch` 才触发 → 内容被当成「保存期间又改了」→ 永远显示「有未保存的修改」。
   *    同步触发让版本号在改内容的**那一刻**就更新，与用户操作同步。
   *
   * ⚠️ **加载与载入最新时不触发** —— 那不是「修改」，
   *    `load()` / `reloadLatest()` 走的是「设置内容」路径，
   *    会在设置后手动同步版本号。
   */
  watch(
    contentMd,
    () => {
      // ⚠️ **抑制初始化时的触发** —— `load()` 会在设置内容后同步版本号
      if (suppressContentWatch) return
      markDirty()
    },
    { flush: 'sync' },
  )

  /** 安排自动保存 —— 30 秒静默期 */
  function scheduleAutosave(): void {
    if (autosaveTimer !== undefined) window.clearTimeout(autosaveTimer)
    autosaveTimer = window.setTimeout(() => {
      void runSave('autosave')
    }, AUTOSAVE_DELAY_MS)
  }

  /**
   * 执行一次保存
   *
   * @param trigger 'manual' | 'autosave' | 'blur'
   *
   * ⚠️ **触发方式只影响「冲突时要不要弹窗」** ——
   *    请求体完全一样（契约 §2.9：自动保存复用更新接口）。
   */
  async function runSave(trigger: 'manual' | 'autosave' | 'blur'): Promise<boolean> {
    // ⚠️ **冲突状态不自动重试**（契约 §2.9）
    if (conflicted.value && trigger !== 'manual') return false

    // ⚠️ **串行化** —— 有请求在飞时先等它结束
    if (inflight !== null) {
      await inflight
    }

    const snapshotVersion = localVersion.value
    saveState.value = 'saving'
    saveError.value = ''

    const request = doSave(snapshotVersion, trigger)
    inflight = request
    try {
      await request
      return true
    } finally {
      inflight = null
    }
  }

  /** 真正的写请求 */
  async function doSave(
    snapshotVersion: number,
    trigger: 'manual' | 'autosave' | 'blur',
  ): Promise<void> {
    try {
      if (articleId.value === null) {
        // 新建 —— 创建后才拿到 id
        const res = await createArticle({
          title: form.value.title,
          slug: form.value.slug,
          summary: form.value.summary,
          contentMd: contentMd.value,
          coverNodeId: form.value.coverNodeId,
          coverUrl: form.value.coverUrl,
          categoryId: form.value.categoryId,
          visibility: form.value.visibility,
          tagIds: form.value.tagIds,
          isTop: form.value.isTop,
        })
        articleId.value = res.id
        revision.value = res.revision
      } else {
        // ⚠️ **更新只带需要改的字段** ——
        //    自动保存**不带** visibility / summary / slug / tagIds（契约 §2.9）
        // ⚠️ **类型标注必须给全字段** —— 否则 TS 会把对象推断成
        //    `{ title, revision }`，后面挂 `req.slug` 就报错
        const req: UpdateArticleRequest = {
          title: form.value.title,
          revision: revision.value,
        }
        if (trigger === 'manual') {
          // ⚠️ **手动保存才带元数据** —— 自动保存只改内容与标题
          req.slug = form.value.slug
          req.summary = form.value.summary
          req.contentMd = contentMd.value
          req.coverNodeId = form.value.coverNodeId
          req.coverUrl = form.value.coverUrl
          req.categoryId = form.value.categoryId
          req.visibility = form.value.visibility
          req.tagIds = form.value.tagIds
          req.isTop = form.value.isTop
        } else {
          req.contentMd = contentMd.value
        }
        const res = await updateArticle(articleId.value, req)
        revision.value = res.revision
        coverWarning.value = res.coverWarning
      }

      conflicted.value = false
      conflictRevision.value = null

      // ⚠️ **「已保存」的判定**：请求成功 **且** 保存的内容 == 当前缓冲区
      //    —— 只看「请求成功过」是错的（需求 §3.1.1）
      if (snapshotVersion === localVersion.value) {
        savedVersion.value = snapshotVersion
        saveState.value = 'saved'
      } else {
        // 保存期间内容又变了 → 仍然是「有未保存的修改」
        saveState.value = 'dirty'
        // ⚠️ **重新安排自动保存** —— 内容变了要再存一次
        scheduleAutosave()
      }
    } catch (err) {
      if (err instanceof ApiError && err.code === ApiCode.CONTENT_MODIFIED) {
        // ⚠️ **40005 —— 保留本地内容，绝不丢弃**
        conflicted.value = true
        saveState.value = 'conflict'
        conflictRevision.value =
          err.fieldErrors?.find((e) => e.field === 'revision')?.current_revision ?? null
        // ⚠️ **自动保存冲突不弹框**（契约 §2.9）—— 弹框会打断写作。
        //    页面层 watch `conflicted` 时要区分「手动保存触发」才弹框。
        return
      }

      saveState.value = 'error'
      saveError.value = err instanceof Error ? err.message : '保存失败'
      // ⚠️ **失败保留已填内容** —— 表单不清空
    }
  }

  /**
   * 「用我的覆盖」—— 带上服务端最新的版本号重新保存
   *
   * ⚠️ **不需要专门接口**（契约 §2.4.1）——
   *    把 revision 改成响应里的 current_revision，重新 PUT。
   */
  async function overwriteWithMine(): Promise<void> {
    if (conflictRevision.value !== null) {
      revision.value = conflictRevision.value
    }
    conflicted.value = false
    await runSave('manual')
  }

  /**
   * 「载入最新」—— 重新 GET，用服务端版本覆盖本地
   *
   * ⚠️ **这会丢弃本地内容** —— 必须先弹确认（页面层的对话框负责）。
   */
  async function reloadLatest(): Promise<void> {
    if (articleId.value === null) return
    const detail: ArticleAdminDetail = await getAdminArticle(articleId.value)
    // ⚠️ **抑制 watch** —— 「载入最新」不是用户的修改
    suppressContentWatch = true
    form.value = toFormModel(detail)
    contentMd.value = detail.contentMd
    revision.value = detail.revision
    coverWarning.value = detail.coverWarning
    conflicted.value = false
    conflictRevision.value = null
    localVersion.value += 1
    savedVersion.value = localVersion.value
    saveState.value = 'saved'
    // ⚠️ **等 DOM 更新后再放开** —— watch 是 post-flush 的
    await nextTick()
    suppressContentWatch = false
  }

  /** 失焦保存 —— 串行化，等在飞请求结束 */
  async function saveOnBlur(): Promise<void> {
    if (!dirty.value) return
    await runSave('blur')
  }

  /** 手动保存 */
  async function saveManually(): Promise<void> {
    await runSave('manual')
  }

  /** 加载已有文章 */
  async function load(id: number): Promise<void> {
    loading.value = true
    loadError.value = ''
    try {
      const detail = await getAdminArticle(id)
      articleId.value = detail.id
      // ⚠️ **抑制 watch** —— 加载不是用户的修改
      suppressContentWatch = true
      form.value = toFormModel(detail)
      contentMd.value = detail.contentMd
      revision.value = detail.revision
      coverWarning.value = detail.coverWarning
      localVersion.value += 1
      savedVersion.value = localVersion.value
      saveState.value = 'saved'
      await nextTick()
      suppressContentWatch = false
    } catch (err) {
      loadError.value = err instanceof Error ? err.message : '文章加载失败'
    } finally {
      loading.value = false
    }
  }

  onBeforeUnmount(() => {
    if (autosaveTimer !== undefined) window.clearTimeout(autosaveTimer)
  })

  return {
    articleId,
    form,
    contentMd,
    revision,
    coverWarning,
    loading,
    loadError,
    saveState,
    conflicted,
    conflictRevision,
    saveError,
    dirty,
    markDirty,
    load,
    saveManually,
    saveOnBlur,
    overwriteWithMine,
    reloadLatest,
  }
}
