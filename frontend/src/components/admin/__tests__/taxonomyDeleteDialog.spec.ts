import { describe, it, expect, beforeEach } from 'vitest'
import { mount } from '@vue/test-utils'
import { nextTick, type App } from 'vue'
import TaxonomyDeleteDialog from '@/components/admin/TaxonomyDeleteDialog.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { CategoryDeletePreview, TagDeletePreview } from '@/types/blog'

/**
 * `TaxonomyDeleteDialog` —— 删除影响提示 + 策略选择
 *
 * ## 钉住的行为
 *
 * | # | 行为 | 为什么重要 |
 * | --- | --- | --- |
 * | 1 | **策略选项只渲染后端给的 `strategies`** | 前端推导会给出后端不支持的策略（比如没有别的分类时给「迁移」）→ 40009 |
 * | 2 | **`delete_articles` 且 >10 篇要手动输入确认** | 误删一批文章的代价不可逆 |
 * | 3 | **文章标题用文本插值** | 标题含 `<script>` 时 v-html 就是 XSS |
 * | 4 | **选了 migrate 但没选目标 → 不能提交** | 后端会报 40009，拦在前端体验更好 |
 *
 * ⚠️ **断言方式** —— `el-dialog` 的内容被 teleport 到 `document.body`，
 *    不在 wrapper 里。所以要用 `document.querySelector` 查。
 */

/** 注册 Element Plus —— 不注册的话 `el-radio` 等退化成原生元素 */
const globalMountOptions = {
  global: { plugins: [{ install(app: App) { setupElementPlus(app) } }] },
}

/**
 * 挂载并返回 wrapper
 *
 * ⚠️ **必须挂到 document.body** —— `el-dialog` 的内容被 teleport 到 body，
 *    不挂上去 `document.querySelector` 查不到。
 *
 * ⚠️ **必须等渲染完成** —— `el-dialog` 打开有动画，
 *    内容在 nextTick + 一帧之后才进 DOM。
 */
async function mountDialog(props: Record<string, unknown>) {
  const wrapper = mount(TaxonomyDeleteDialog, {
    props: props as never,
    attachTo: document.body,
    ...globalMountOptions,
  })
  await nextTick()
  await new Promise((r) => setTimeout(r, 20))
  await nextTick()
  return wrapper
}

/** 查所有策略选项的文字 */
function strategyLabels(): string[] {
  return Array.from(document.querySelectorAll('.el-radio')).map((el) =>
    (el.textContent ?? '').trim(),
  )
}

/** 查确认按钮 */
function confirmButton(): HTMLButtonElement | null {
  const buttons = Array.from(
    document.querySelectorAll('.el-dialog__footer button'),
  ) as HTMLButtonElement[]
  return buttons.at(-1) ?? null
}

/** 分类影响预检 */
function makeCategoryImpact(
  overrides: Partial<CategoryDeletePreview> = {},
): CategoryDeletePreview {
  return {
    category: {
      id: 1,
      name: '技术',
      slug: 'tech',
      description: null,
      sortOrder: 0,
      coverUrl: null,
      coverNodeId: null,
      articleCount: 3,
    },
    affectedArticles: 3,
    articles: [
      { id: 1, title: '第一篇', visibility: 'public' },
      { id: 2, title: '第二篇', visibility: 'draft' },
    ],
    strategies: [
      { value: 'uncategorize', label: '把文章置为未分类' },
      { value: 'migrate', label: '迁移到其它分类' },
      { value: 'delete_articles', label: '连文章一起删除' },
    ],
    hasOtherCategories: true,
    migrateTargets: [
      {
        id: 2,
        name: '生活',
        slug: 'life',
        description: null,
        sortOrder: 1,
        coverUrl: null,
        coverNodeId: null,
        articleCount: 1,
      },
    ],
    ...overrides,
  }
}

/** 等 DOM 更新 */
async function flush(): Promise<void> {
  await new Promise((r) => setTimeout(r, 0))
}

beforeEach(() => {
  document.body.innerHTML = ''
})

describe('TaxonomyDeleteDialog —— 策略选项', () => {
  it('⚠️ 只渲染后端给的策略，不自己推导', async () => {
    await mountDialog({
      modelValue: true,
      kind: 'category',
      impact: makeCategoryImpact(),
    })

    expect(strategyLabels()).toEqual([
      '把文章置为未分类',
      '迁移到其它分类',
      '连文章一起删除',
    ])
  })

  it('⚠️ 后端只给一个策略时就只显示一个', async () => {
    await mountDialog({
      modelValue: true,
      kind: 'category',
      impact: makeCategoryImpact({
        strategies: [{ value: 'uncategorize', label: '把文章置为未分类' }],
        hasOtherCategories: false,
        migrateTargets: [],
      }),
    })

    expect(strategyLabels()).toHaveLength(1)
    // ⚠️ **没有别的分类时不该出现「迁移」**
    expect(document.body.textContent).not.toContain('迁移到其它分类')
  })

  it('默认选中后端给的第一个策略', async () => {
    await mountDialog({
      modelValue: true,
      kind: 'category',
      impact: makeCategoryImpact(),
    })

    // ⚠️ `is-checked` 在 `.el-radio__input` 上，不在 `.el-radio` 上
    const first = document.querySelectorAll('.el-radio__input')[0]
    expect(first.className).toContain('is-checked')
  })
})

describe('TaxonomyDeleteDialog —— 删除文章的后果提示', () => {
  it('选了 delete_articles → 出现红色警示（带具体数量）', async () => {
    await mountDialog({
      modelValue: true,
      kind: 'category',
      impact: makeCategoryImpact(),
    })

    const radios = document.querySelectorAll('.el-radio')
    ;(radios[2] as HTMLElement).click()
    await flush()

    // ⚠️ **警示条要带具体数量** —— 「会连带删除文章」没数量，
    //    管理员不知道是 3 篇还是 300 篇
    expect(document.body.textContent).toContain('此操作会连带删除 3 篇文章，不可撤销')
  })

  it('⚠️ 每个策略选项都带一行说明', async () => {
    await mountDialog({
      modelValue: true,
      kind: 'category',
      impact: makeCategoryImpact(),
    })

    // ⚠️ **「置为未分类」听起来像文章会消失** —— 说明行消除歧义
    expect(document.body.textContent).toContain('保留全部文章，只把分类清空')
    expect(document.body.textContent).toContain('这些文章会移到下面选中的分类')
    expect(document.body.textContent).toContain('受影响的文章会一起被删除，无法撤销')
  })

  it('⚠️ >10 篇时要求手动输入数量', async () => {
    const impact = makeCategoryImpact({
      affectedArticles: 12,
      articles: Array.from({ length: 12 }, (_, i) => ({
        id: i + 1,
        title: `文章 ${i + 1}`,
        visibility: 'public' as const,
      })),
    })

    await mountDialog({ modelValue: true, kind: 'category', impact })

    const radios = document.querySelectorAll('.el-radio')
    ;(radios[2] as HTMLElement).click()
    await flush()

    // ⚠️ 手动确认输入框出现
    expect(document.querySelector('.taxonomy-delete__confirm-input')).not.toBeNull()
    // ⚠️ **没输入不能提交**
    expect(confirmButton()?.disabled).toBe(true)
  })

  it('≤10 篇时不要求手动输入', async () => {
    await mountDialog({
      modelValue: true,
      kind: 'category',
      impact: makeCategoryImpact({ affectedArticles: 5 }),
    })

    const radios = document.querySelectorAll('.el-radio')
    ;(radios[2] as HTMLElement).click()
    await flush()

    expect(document.querySelector('.taxonomy-delete__confirm-input')).toBeNull()
  })
})

describe('TaxonomyDeleteDialog —— XSS 防护', () => {
  it('⚠️ 文章标题用文本插值，不渲染成 HTML', async () => {
    const impact = makeCategoryImpact({
      articles: [{ id: 1, title: '<img src=x onerror=alert(1)>', visibility: 'public' }],
    })

    await mountDialog({ modelValue: true, kind: 'category', impact })

    // ⚠️ **不能真的产生 img 元素**
    expect(document.querySelector('.taxonomy-delete__articles img')).toBeNull()
    // 标题应该是纯文本
    expect(document.body.textContent).toContain('<img src=x onerror=alert(1)>')
  })
})

describe('TaxonomyDeleteDialog —— 迁移目标', () => {
  it('选了 migrate → 出现目标下拉', async () => {
    await mountDialog({
      modelValue: true,
      kind: 'category',
      impact: makeCategoryImpact(),
    })

    const radios = document.querySelectorAll('.el-radio')
    ;(radios[1] as HTMLElement).click()
    await flush()

    expect(document.querySelector('.taxonomy-delete__target')).not.toBeNull()
  })

  it('⚠️ 没选目标时不能提交', async () => {
    await mountDialog({
      modelValue: true,
      kind: 'category',
      impact: makeCategoryImpact(),
    })

    const radios = document.querySelectorAll('.el-radio')
    ;(radios[1] as HTMLElement).click()
    await flush()

    expect(confirmButton()?.disabled).toBe(true)
  })
})

describe('TaxonomyDeleteDialog —— 无影响文章', () => {
  it('0 篇时给轻量提示，不渲染策略选项', async () => {
    await mountDialog({
      modelValue: true,
      kind: 'category',
      impact: makeCategoryImpact({ affectedArticles: 0, articles: [] }),
    })

    expect(document.body.textContent).toContain('可以直接删除')
    expect(strategyLabels()).toHaveLength(0)
  })
})

describe('TaxonomyDeleteDialog —— 标签模式', () => {
  it('标签只渲染 unbind / delete_articles', async () => {
    const impact: TagDeletePreview = {
      tag: { id: 3, name: 'Rust', slug: 'rust', color: 'primary', articleCount: 2 },
      affectedArticles: 2,
      articles: [{ id: 1, title: '文章', visibility: 'public' }],
      strategies: [
        { value: 'unbind', label: '仅解除关联，文章保留' },
        { value: 'delete_articles', label: '连文章一起删除' },
      ],
    }

    await mountDialog({ modelValue: true, kind: 'tag', impact })

    expect(strategyLabels()).toEqual(['仅解除关联，文章保留', '连文章一起删除'])
  })
})
