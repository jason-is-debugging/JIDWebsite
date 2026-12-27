import { beforeEach, describe, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createPinia } from 'pinia'
import type { App } from 'vue'
import ArticleUploadDialog from '@/components/admin/ArticleUploadDialog.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import { commitUploadedArticle, parseUploadedMarkdown } from '@/api/phaseFour'
import type { ArticleUploadParsePayload } from '@/types/phaseFour'

vi.mock('@/api/phaseFour', () => ({
  parseUploadedMarkdown: vi.fn(),
  commitUploadedArticle: vi.fn(),
}))

const mockParse = vi.mocked(parseUploadedMarkdown)
const mockCommit = vi.mocked(commitUploadedArticle)

const parsed: ArticleUploadParsePayload = {
  filename: 'post.md',
  title: '本地文章',
  slug: 'local-post',
  publishedAt: '2026-01-01T00:00:00Z',
  category: '技术',
  categoryId: 3,
  categoryName: '技术',
  tags: ['Rust'],
  tagIds: [7],
  tagNames: ['Rust'],
  visibility: 'draft',
  summary: '本地摘要',
  cover: null,
  coverNodeId: null,
  contentMd: '# 本地文章\n\n正文',
  originalMd: '\uFEFF# 本地文章\r\n\r\n正文',
  conflict: null,
}

/** Element Plus 抽屉把内容 teleport 到 body，后续查询都在 body 上做 */
function mountDialog() {
  const wrapper = mount(ArticleUploadDialog, {
    props: { modelValue: true, categories: [{ id: 3, name: '技术' }], tags: [{ id: 7, name: 'Rust' }] },
    attachTo: document.body,
    global: {
      plugins: [createPinia(), { install(app: App) { setupElementPlus(app) } }],
    },
  })
  return { wrapper, dialog: document.body.querySelector('.el-drawer') as HTMLElement }
}

function clickButton(label: string): HTMLElement {
  const buttons = [...document.body.querySelectorAll<HTMLElement>('button')]
  const target = buttons.find((b) => b.textContent?.includes(label))
  expect(target, `找不到按钮：${label}`).toBeDefined()
  return target!
}

/** 通过 ElUpload 的原生 input 走完整的文件选择流程 */
async function selectFile(file: File): Promise<void> {
  await flushPromises()
  const input = document.body.querySelector<HTMLInputElement>('input.el-upload__input')
  expect(input).not.toBeNull()
  Object.defineProperty(input!, 'files', { value: [file], configurable: true })
  input!.dispatchEvent(new Event('change', { bubbles: true }))
  await flushPromises()
}

/** 在抽屉 DOM 内点击指定文案的 el-radio */
function clickRadio(label: string): void {
  const radio = [...document.body.querySelectorAll<HTMLElement>('.el-radio')].find((r) =>
    r.textContent?.includes(label),
  )
  expect(radio, `找不到单选：${label}`).toBeDefined()
  ;(radio!.querySelector('input') as HTMLInputElement).click()
}

beforeEach(() => {
  document.body.innerHTML = ''
  vi.clearAllMocks()
  mockParse.mockResolvedValue(parsed)
  mockCommit.mockResolvedValue({
    articleId: 100,
    slug: 'local-post',
    overwritten: false,
    warnings: [],
  })
})

describe('本地 Markdown 推送确认页（P-01..P-07）', () => {
  it('上传解析后展示可编辑字段，确认时提交解析字段', async () => {
    mountDialog()
    const file = new File(['# hi'], 'post.md', { type: 'text/markdown' })
    await selectFile(file)

    expect(mockParse).toHaveBeenCalledWith(file)
    expect(document.body.textContent).toContain('正文预览')

    expect(clickButton('确认入库').hasAttribute('disabled')).toBe(false)
    clickButton('确认入库').click()
    await flushPromises()

    expect(mockCommit).toHaveBeenCalledWith(
      expect.objectContaining({
        filename: 'post.md',
        title: '本地文章',
        slug: 'local-post',
        conflictStrategy: 'error',
        taxonomyMissing: 'skip',
        categoryId: 3,
        tagIds: [7],
        originalMd: parsed.originalMd,
      }),
    )
  })

  it('同 slug 冲突时必须显式选择策略，未选择不可提交', async () => {
    mockParse.mockResolvedValue({
      ...parsed,
      conflict: { articleId: 55, title: '已有文章', slug: 'local-post' },
    })
    mountDialog()
    await selectFile(new File(['# hi'], 'post.md'))
    expect(document.body.textContent).toContain('已有文章')
    expect(clickButton('确认入库').hasAttribute('disabled')).toBe(true)

    clickRadio('覆盖')
    await flushPromises()
    expect(clickButton('确认入库').hasAttribute('disabled')).toBe(false)
    clickButton('确认入库').click()
    await flushPromises()
    expect(mockCommit).toHaveBeenCalledWith(
      expect.objectContaining({ conflictStrategy: 'overwrite' }),
    )
  })

  it('非 .md 文件与解析失败都显示友好提示且保留重试入口', async () => {
    mountDialog()
    await selectFile(new File(['x'], 'notes.txt'))
    expect(document.body.textContent).toContain('请选择 .md 文件')

    mockParse.mockRejectedValueOnce(new Error('500'))
    await selectFile(new File(['# hi'], 'post.md'))
    expect(document.body.textContent).toContain('文件解析失败')
    expect(document.body.querySelector('input.el-upload__input')).not.toBeNull()
  })

  it('入库失败时保留已填写内容与原文', async () => {
    mockCommit.mockRejectedValueOnce(new Error('network'))
    mountDialog()
    await selectFile(new File(['# hi'], 'post.md'))
    clickButton('确认入库').click()
    await flushPromises()

    expect(document.body.textContent).toContain('入库失败')
    expect(document.body.textContent).toContain('本地文章')
  })

  it('未匹配分类标签时可切换为自动新建', async () => {
    mockParse.mockResolvedValue({
      ...parsed,
      categoryName: '新分类',
      tagNames: ['新标签'],
      tagIds: [],
      categoryId: null,
    })
    mountDialog()
    await selectFile(new File(['# hi'], 'post.md'))
    const checkbox = document.body.querySelector<HTMLInputElement>('.article-upload__check input')
    expect(checkbox).not.toBeNull()
    checkbox!.click()
    await flushPromises()
    clickButton('确认入库').click()
    await flushPromises()

    expect(mockCommit).toHaveBeenCalledWith(
      expect.objectContaining({
        taxonomyMissing: 'create',
        categoryName: '新分类',
        categoryId: null,
        tagNames: ['新标签'],
      }),
    )
  })
})
