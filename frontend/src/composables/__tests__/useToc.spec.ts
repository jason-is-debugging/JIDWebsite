import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { ref, nextTick, defineComponent, h, type Ref } from 'vue'
import { mount } from '@vue/test-utils'
import { useToc, TOC_THRESHOLD_OFFSET } from '@/composables/useToc'
import type { HeadingAnchor } from '@/types/markdown'

/**
 * `useToc` —— 侧边目录的滚动跟随
 *
 * ## 钉住的行为
 *
 * | # | 行为 | 为什么重要 |
 * | --- | --- | --- |
 * | 1 | **选「最后一个在阈值线以上」的标题** | 选「第一个在视口内」的话，长标题跨过阈值线时高亮来回跳 |
 * | 2 | **阈值线 > 0** | 顶栏是 sticky 的，阈值必须是 0 的话标题刚被遮住就切高亮 |
 * | 3 | **滚到底部 → 高亮最后一个** | 短文章滚到底后高亮停在空值 |
 * | 4 | **标题列表变化 → 重新计算** | `MarkdownView` 是异步渲染的，挂载时还没有标题 |
 *
 * ⚠️ **必须挂在组件里测** —— `useToc` 用了 `onMounted` / `onBeforeUnmount`，
 *    裸调用时生命周期钩子不会触发。
 */

/** 造一个假的标题元素 */
function makeHeadingEl(id: string, top: number): HTMLElement {
  const el = document.createElement('div')
  el.id = id
  el.getBoundingClientRect = () =>
    ({
      top,
      bottom: top + 30,
      height: 30,
      left: 0,
      right: 0,
      width: 100,
      x: 0,
      y: top,
    }) as DOMRect
  document.body.appendChild(el)
  return el
}

const headings: HeadingAnchor[] = [
  { id: 'h1', text: '一', level: 1 },
  { id: 'h2', text: '二', level: 2 },
  { id: 'h3', text: '三', level: 3 },
]

/**
 * 挂一个用 `useToc` 的组件
 *
 * @param list 标题列表的 ref —— 测试里可以改它
 */
function mountToc(list: Ref<HeadingAnchor[]>) {
  let result: ReturnType<typeof useToc> | null = null
  const wrapper = mount(
    defineComponent({
      setup() {
        result = useToc(list)
        return () => h('div')
      },
    }),
  )
  return { wrapper, toc: result! }
}

beforeEach(() => {
  document.body.innerHTML = ''
  // ⚠️ 默认「不在底部」
  Object.defineProperty(window, 'innerHeight', { value: 800, configurable: true })
  Object.defineProperty(window, 'scrollY', { value: 0, configurable: true })
  Object.defineProperty(document.body, 'scrollHeight', { value: 4000, configurable: true })
})

afterEach(() => {
  vi.useRealTimers()
})

describe('useToc —— 阈值线', () => {
  it('阈值线大于 0 —— 顶栏是 sticky 的', () => {
    // ⚠️ **阈值必须是正数** —— 否则标题被顶栏遮住时就切高亮
    expect(TOC_THRESHOLD_OFFSET).toBeGreaterThan(0)
  })
})

describe('useToc —— 当前章节判定', () => {
  it('标题都在阈值线以下 → 没有高亮', async () => {
    makeHeadingEl('h1', 500)
    makeHeadingEl('h2', 600)
    makeHeadingEl('h3', 700)

    const list = ref<HeadingAnchor[]>(headings)
    const { toc } = mountToc(list)
    await nextTick()

    expect(toc.activeId.value).toBe('')
  })

  it('⚠️ 选「最后一个在阈值线以上」的标题', async () => {
    // h1 在线上方，h2 也在线上方，h3 在下方 → 当前是 h2
    makeHeadingEl('h1', 10)
    makeHeadingEl('h2', 50)
    makeHeadingEl('h3', 500)

    const list = ref<HeadingAnchor[]>(headings)
    const { toc } = mountToc(list)
    await nextTick()

    expect(toc.activeId.value).toBe('h2')
  })

  it('⚠️ 滚到页面底部 → 高亮最后一个标题', async () => {
    makeHeadingEl('h1', 500)
    makeHeadingEl('h2', 600)
    makeHeadingEl('h3', 700)

    // ⚠️ **已经在底部** —— 最后一个标题还没到阈值线
    Object.defineProperty(window, 'scrollY', { value: 3200, configurable: true })

    const list = ref<HeadingAnchor[]>(headings)
    const { toc } = mountToc(list)
    await nextTick()

    expect(toc.activeId.value).toBe('h3')
  })

  it('标题列表为空 → 没有高亮', async () => {
    const list = ref<HeadingAnchor[]>([])
    const { toc } = mountToc(list)
    await nextTick()

    expect(toc.activeId.value).toBe('')
  })

  it('⚠️ 标题列表变化 → 重新计算', async () => {
    makeHeadingEl('h1', 10)
    makeHeadingEl('h2', 500)

    const list = ref<HeadingAnchor[]>([headings[0]!])
    const { toc } = mountToc(list)
    await nextTick()
    expect(toc.activeId.value).toBe('h1')

    // ⚠️ **异步渲染后标题变多了** —— 高亮要跟着更新
    list.value = headings
    await nextTick()
    expect(toc.activeId.value).toBe('h1')
  })
})
