import { describe, it, expect, vi, beforeEach } from 'vitest'
import { useArticleEditor } from '@/composables/useArticleEditor'
import { ApiCode, ApiError } from '@/types/common'
import type { ArticleAdminDetail } from '@/types/blog'

/**
 * `useArticleEditor` —— 编辑器状态与保存逻辑
 *
 * ## 为什么这几个行为必须钉住
 *
 * | # | 行为 | 不钉住的后果 |
 * | --- | --- | --- |
 * | 1 | **「已保存」要比对版本号** | 只看「请求成功」→ 明明还有未保存的改动却显示「已保存」，**丢稿** |
 * | 2 | **并发请求串行化** | 两次保存并发 → 后到的响应覆盖先到的，revision 对不上，**下次保存必冲突** |
 * | 3 | **自动保存不带 visibility** | 自动保存把草稿改成公开了 —— **意外发布** |
 * | 4 | **冲突不丢本地内容** | 冲突时清空编辑器 → **稿子没了** |
 * | 5 | **「用我的覆盖」= 带新 revision 重发** | 做成「刷新」→ 用户的编辑被覆盖，**丢稿** |
 */

const updateArticle = vi.fn()
const createArticle = vi.fn()
const getAdminArticle = vi.fn()

vi.mock('@/api/blogAdmin', () => ({
  updateArticle: (...args: unknown[]) => updateArticle(...args),
  createArticle: (...args: unknown[]) => createArticle(...args),
  getAdminArticle: (...args: unknown[]) => getAdminArticle(...args),
}))

/** 造一个后台详情 */
function makeDetail(overrides: Partial<ArticleAdminDetail> = {}): ArticleAdminDetail {
  return {
    id: 7,
    title: '原标题',
    slug: 'yuan-ti-title',
    summary: '原摘要',
    contentMd: '原正文',
    coverUrl: null,
    coverNodeId: null,
    coverExternalUrl: null,
    category: null,
    tags: [],
    visibility: 'draft',
    isTop: false,
    viewCount: 0,
    wordCount: 4,
    readingMinutes: 1,
    revision: 3,
    prev: null,
    next: null,
    publishedAt: null,
    createdAt: '',
    updatedAt: '',
    coverWarning: null,
    ...overrides,
  }
}

/** 造一个 40005 冲突错误 */
function conflictError(currentRevision: number): ApiError {
  return new ApiError(ApiCode.CONTENT_MODIFIED, '文章已被修改，请刷新后重试', 'req-1', [
    { field: 'revision', message: '版本冲突', expected_revision: 3, current_revision: currentRevision },
  ])
}

beforeEach(() => {
  updateArticle.mockReset()
  createArticle.mockReset()
  getAdminArticle.mockReset()
  // ⚠️ **默认成功** —— 返回新的 revision
  updateArticle.mockImplementation(async () => makeDetail({ revision: 4 }))
  createArticle.mockImplementation(async () => ({ id: 9, slug: 'new-slug', revision: 1, warnings: [] }))
  getAdminArticle.mockImplementation(async () => makeDetail())
})

describe('useArticleEditor —— 加载', () => {
  it('加载后表单与正文被填充，状态是「已保存」', async () => {
    const editor = useArticleEditor()
    await editor.load(7)

    expect(editor.form.value.title).toBe('原标题')
    expect(editor.contentMd.value).toBe('原正文')
    expect(editor.revision.value).toBe(3)
    expect(editor.saveState.value).toBe('saved')
    expect(editor.dirty.value).toBe(false)
  })

  it('加载失败记错误，不抛异常', async () => {
    getAdminArticle.mockRejectedValueOnce(new Error('文章不存在'))
    const editor = useArticleEditor()
    await editor.load(7)

    expect(editor.loadError.value).toBe('文章不存在')
    expect(editor.loading.value).toBe(false)
  })
})

describe('useArticleEditor —— 保存', () => {
  it('手动保存带全部元数据', async () => {
    const editor = useArticleEditor()
    await editor.load(7)
    editor.form.value.visibility = 'public'
    editor.contentMd.value = '新正文'

    await editor.saveManually()

    expect(updateArticle).toHaveBeenCalledTimes(1)
    const [id, req] = updateArticle.mock.calls[0]
    expect(id).toBe(7)
    expect(req.visibility).toBe('public')
    expect(req.contentMd).toBe('新正文')
    expect(req.revision).toBe(3)
  })

  it('⚠️ 自动保存不带 visibility —— 不会意外发布', async () => {
    const editor = useArticleEditor()
    await editor.load(7)
    editor.form.value.visibility = 'public'
    editor.form.value.summary = '手写摘要'
    editor.contentMd.value = '新正文'

    await editor.saveOnBlur()

    expect(updateArticle).toHaveBeenCalledTimes(1)
    const [, req] = updateArticle.mock.calls[0]
    // ⚠️ **visibility 不能出现** —— 自动保存把草稿改成公开等于意外发布
    expect(req.visibility).toBeUndefined()
    // 正文必须带上
    expect(req.contentMd).toBe('新正文')
  })

  it('⚠️ 自动保存带除 visibility 外的元信息 —— 元信息不存就是数据丢失', async () => {
    const editor = useArticleEditor()
    await editor.load(7)
    editor.form.value.categoryId = 3
    editor.form.value.tagIds = [1, 2]
    editor.form.value.summary = '手写摘要'
    editor.form.value.slug = 'my-slug'
    editor.form.value.isTop = true
    editor.contentMd.value = '新正文'

    await editor.saveOnBlur()

    const [, req] = updateArticle.mock.calls[0]
    expect(req.categoryId).toBe(3)
    expect(req.tagIds).toEqual([1, 2])
    expect(req.summary).toBe('手写摘要')
    expect(req.slug).toBe('my-slug')
    expect(req.isTop).toBe(true)
    // ⚠️ **visibility 仍然不带**
    expect(req.visibility).toBeUndefined()
  })

  it('新建时先创建，拿到 id 后再建就是更新', async () => {
    const editor = useArticleEditor()
    editor.form.value.title = '新文章'

    await editor.saveManually()

    expect(createArticle).toHaveBeenCalledTimes(1)
    expect(editor.articleId.value).toBe(9)
    expect(editor.revision.value).toBe(1)
  })

  it('保存成功后 revision 更新', async () => {
    const editor = useArticleEditor()
    await editor.load(7)
    await editor.saveManually()
    expect(editor.revision.value).toBe(4)
  })
})

describe('useArticleEditor —— 「已保存」的判定', () => {
  it('⚠️ 保存期间又改了内容 → 仍然是「有未保存的修改」', async () => {
    const editor = useArticleEditor()
    await editor.load(7)

    // ⚠️ 模拟「请求还在飞的时候用户又改了内容」
    let resolveUpdate: (v: ArticleAdminDetail) => void = () => {}
    updateArticle.mockImplementationOnce(
      () => new Promise<ArticleAdminDetail>((resolve) => { resolveUpdate = resolve }),
    )

    editor.contentMd.value = '第一次的改动'
    const saving = editor.saveManually()

    // 保存还在飞 —— 用户又改了一次
    editor.contentMd.value = '第二次的改动'

    resolveUpdate(makeDetail({ revision: 4 }))
    await saving

    // ⚠️ **不能显示「已保存」** —— 第二次的改动还没存
    expect(editor.saveState.value).toBe('dirty')
    expect(editor.dirty.value).toBe(true)
  })

  it('保存成功且期间没再改 → 「已保存」', async () => {
    const editor = useArticleEditor()
    await editor.load(7)
    // ⚠️ **改 contentMd 就会自动标记 dirty** —— composable 自己 watch
    editor.contentMd.value = '改动'

    await editor.saveManually()

    expect(editor.saveState.value).toBe('saved')
    expect(editor.dirty.value).toBe(false)
  })
})

describe('useArticleEditor —— 并发串行化', () => {
  it('⚠️ 两次保存并发 → 第二个等第一个结束，不并发发', async () => {
    const editor = useArticleEditor()
    await editor.load(7)

    const order: string[] = []
    let firstResolve: (v: ArticleAdminDetail) => void = () => {}

    updateArticle
      .mockImplementationOnce(
        () =>
          new Promise<ArticleAdminDetail>((resolve) => {
            firstResolve = resolve
            order.push('first-start')
          }),
      )
      .mockImplementationOnce(async () => {
        order.push('second-start')
        return makeDetail({ revision: 5 })
      })

    const first = editor.saveManually()
    const second = editor.saveManually()

    // ⚠️ 第二个**不应该**已经发出去了
    expect(order).toEqual(['first-start'])

    firstResolve(makeDetail({ revision: 4 }))
    await first
    await second

    // ⚠️ 顺序必须是 first → second（没有并发）
    expect(order).toEqual(['first-start', 'second-start'])
  })
})

describe('useArticleEditor —— 40005 冲突', () => {
  it('⚠️ 冲突时保留本地内容，绝不丢弃', async () => {
    const editor = useArticleEditor()
    await editor.load(7)
    editor.contentMd.value = '我的重要内容'

    updateArticle.mockRejectedValueOnce(conflictError(5))
    await editor.saveManually()

    // ⚠️ **本地内容必须还在**
    expect(editor.contentMd.value).toBe('我的重要内容')
    expect(editor.conflicted.value).toBe(true)
    expect(editor.saveState.value).toBe('conflict')
    expect(editor.conflictRevision.value).toBe(5)
  })

  it('「用我的覆盖」= 带服务端最新 revision 重发 PUT', async () => {
    const editor = useArticleEditor()
    await editor.load(7)
    editor.contentMd.value = '我的内容'

    updateArticle.mockRejectedValueOnce(conflictError(5))
    await editor.saveManually()
    expect(editor.conflicted.value).toBe(true)

    // 覆盖 —— 第二次请求应该带 revision: 5
    updateArticle.mockImplementationOnce(async () => makeDetail({ revision: 6 }))
    await editor.overwriteWithMine()

    expect(updateArticle).toHaveBeenCalledTimes(2)
    const [, req] = updateArticle.mock.calls[1]
    // ⚠️ **必须是服务端给的 current_revision**，不是原来的 3
    expect(req.revision).toBe(5)
    expect(editor.conflicted.value).toBe(false)
    expect(editor.revision.value).toBe(6)
  })

  it('「载入最新」= 重新 GET，用服务端版本覆盖本地', async () => {
    const editor = useArticleEditor()
    await editor.load(7)
    editor.contentMd.value = '我的内容'

    updateArticle.mockRejectedValueOnce(conflictError(5))
    await editor.saveManually()

    getAdminArticle.mockResolvedValueOnce(makeDetail({ contentMd: '服务端的内容', revision: 5 }))
    await editor.reloadLatest()

    expect(editor.contentMd.value).toBe('服务端的内容')
    expect(editor.revision.value).toBe(5)
    expect(editor.conflicted.value).toBe(false)
  })

  it('非 40005 的错误 → 状态是 error，保留已填内容', async () => {
    const editor = useArticleEditor()
    await editor.load(7)
    editor.contentMd.value = '我的内容'

    updateArticle.mockRejectedValueOnce(new ApiError(ApiCode.INTERNAL_ERROR, '服务器炸了'))
    await editor.saveManually()

    expect(editor.saveState.value).toBe('error')
    expect(editor.saveError.value).toBe('服务器炸了')
    // ⚠️ 失败保留已填内容
    expect(editor.contentMd.value).toBe('我的内容')
  })
})

describe('useArticleEditor —— dirty 标记', () => {
  it('markDirty 让状态变成 dirty', async () => {
    const editor = useArticleEditor()
    await editor.load(7)
    expect(editor.dirty.value).toBe(false)

    editor.markDirty()
    expect(editor.dirty.value).toBe(true)
    expect(editor.saveState.value).toBe('dirty')
  })
})

/**
 * ⚠️ **P1 —— 只改元信息时的数据丢失路径**
 *
 * ## 原来的 bug
 *
 * `form` 没有被 watch → 改分类 / 标签 / 可见性 / 封面 / 摘要 / 别名 / 置顶时
 * `localVersion` 不变 → `markDirty()` 不触发 → 状态永远停在「已保存」。
 * 管理员看到「已保存」就走了 → 元信息根本没提交到后端 → **丢数据**。
 */
describe('useArticleEditor —— P1 元信息改动', () => {
  it('⚠️ 只改分类（不动正文）→ 状态变「有未保存的修改」', async () => {
    const editor = useArticleEditor()
    await editor.load(7)
    expect(editor.saveState.value).toBe('saved')

    // ⚠️ **只改分类，正文一个字没动**
    editor.form.value.categoryId = 3

    expect(editor.dirty.value).toBe(true)
    expect(editor.saveState.value).toBe('dirty')
  })

  it('⚠️ 只改标签 → 状态变「有未保存的修改」', async () => {
    const editor = useArticleEditor()
    await editor.load(7)

    editor.form.value.tagIds = [5, 6]

    expect(editor.saveState.value).toBe('dirty')
  })

  it('⚠️ 只改可见性 → 状态变「有未保存的修改」', async () => {
    const editor = useArticleEditor()
    await editor.load(7)

    editor.form.value.visibility = 'public'

    expect(editor.saveState.value).toBe('dirty')
  })

  it('⚠️ 只改摘要 / 别名 / 封面 / 置顶 → 状态变「有未保存的修改」', async () => {
    const editor = useArticleEditor()
    await editor.load(7)

    editor.form.value.summary = '新摘要'
    expect(editor.saveState.value).toBe('dirty')

    await editor.saveManually()
    editor.form.value.slug = 'new-slug'
    expect(editor.saveState.value).toBe('dirty')

    await editor.saveManually()
    editor.form.value.coverNodeId = 12
    expect(editor.saveState.value).toBe('dirty')

    await editor.saveManually()
    editor.form.value.isTop = true
    expect(editor.saveState.value).toBe('dirty')
  })

  it('⚠️ 自动保存的请求体带 categoryId，但不带 visibility', async () => {
    const editor = useArticleEditor()
    await editor.load(7)

    // ⚠️ **只改分类，不动正文**
    editor.form.value.categoryId = 3
    editor.form.value.visibility = 'public'

    await editor.saveOnBlur()

    expect(updateArticle).toHaveBeenCalledTimes(1)
    const [, req] = updateArticle.mock.calls[0]
    // ⚠️ **分类必须带** —— 不带就存不进去
    expect(req.categoryId).toBe(3)
    // ⚠️ **可见性不带** —— 自动保存不该悄悄发布
    expect(req.visibility).toBeUndefined()
  })

  it('⚠️ 加载已有文章不会误判成「有未保存的修改」', async () => {
    const editor = useArticleEditor()
    await editor.load(7)

    // ⚠️ **load() 会整体替换 form** —— 不抑制 watch 的话加载完就是 dirty
    expect(editor.dirty.value).toBe(false)
    expect(editor.saveState.value).toBe('saved')
  })

  it('⚠️ 「载入最新」后也不会误判成「有未保存的修改」', async () => {
    const editor = useArticleEditor()
    await editor.load(7)
    editor.form.value.categoryId = 3
    expect(editor.dirty.value).toBe(true)

    getAdminArticle.mockResolvedValueOnce(
      makeDetail({ category: { id: 9, name: '其他', slug: 'other' }, revision: 5 }),
    )
    await editor.reloadLatest()

    expect(editor.dirty.value).toBe(false)
    expect(editor.saveState.value).toBe('saved')
  })

  it('⚠️ 元信息改了之后保存成功 → 判定「已保存」', async () => {
    const editor = useArticleEditor()
    await editor.load(7)
    editor.form.value.categoryId = 3

    await editor.saveManually()

    // ⚠️ **「已保存」要反映元信息也存了** —— 只有一个版本号计数器
    expect(editor.saveState.value).toBe('saved')
    expect(editor.dirty.value).toBe(false)
  })

  it('⚠️ 保存期间又改了元信息 → 仍然是「有未保存的修改」', async () => {
    const editor = useArticleEditor()
    await editor.load(7)

    let resolveUpdate: (v: ArticleAdminDetail) => void = () => {}
    updateArticle.mockImplementationOnce(
      () => new Promise<ArticleAdminDetail>((resolve) => { resolveUpdate = resolve }),
    )

    editor.form.value.categoryId = 3
    const saving = editor.saveManually()

    // 保存还在飞 —— 用户又改了分类
    editor.form.value.categoryId = 7

    resolveUpdate(makeDetail({ revision: 4 }))
    await saving

    expect(editor.saveState.value).toBe('dirty')
    expect(editor.dirty.value).toBe(true)
  })
})
