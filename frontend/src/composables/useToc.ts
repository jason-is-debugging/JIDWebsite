import { onBeforeUnmount, onMounted, ref, watch, type Ref } from 'vue'
import type { HeadingAnchor } from '@/types/markdown'

/**
 * 侧边目录的滚动跟随
 *
 * ## 为什么单独抽出来
 *
 * `ArticleToc.vue` 只负责**渲染**目录列表与响应点击；
 * 「滚动到哪一节 → 哪个高亮」是**与 DOM 测量相关的状态逻辑**，
 * 混在组件里会让组件既管渲染又管测量，职责不单一。
 *
 * ## 核心算法
 *
 * 1. 监听滚动（节流 100ms）
 * 2. 取所有标题元素的视口位置
 * 3. 找出**最后一个在阈值线以上**的标题 —— 那就是当前章节
 * 4. 更新 `activeId`
 *
 * ⚠️ **用「最后一个在阈值线以上」而不是「第一个在视口内」** ——
 *    后者会在标题很长时来回跳（一个标题跨过阈值线，两个判定结果相反）。
 */

/**
 * 阈值线 —— 距视口顶部多少像素算「进入」
 *
 * ⚠️ **不是 0** —— 顶栏是 sticky 的，阈值要大于顶栏高度，
 *    否则标题刚被顶栏遮住就切换高亮。
 */
export const TOC_THRESHOLD_OFFSET = 96

/** 节流间隔 —— 需求 F-09 第 3 条「快速滚动不抖」 */
const THROTTLE_MS = 100

/**
 * 侧边目录的滚动跟随高亮
 *
 * @param headings 标题锚点列表 —— 由 `MarkdownView` 的 `ready` 事件提供
 */
export function useToc(headings: Ref<HeadingAnchor[]>) {
  /** 当前高亮的标题 id */
  const activeId = ref<string>('')

  /** 节流计时器 */
  let throttleTimer: number | undefined
  /**
   * 请求序号 —— 丢弃过期计算
   *
   * ⚠️ 快速滚动时可能有多个 `computeActive` 在飞 ——
   *    用序号保证只有最后一次的结果生效。
   */
  let computeSeq = 0

  /** 是否已滚到页面底部 */
  function isAtBottom(): boolean {
    return window.innerHeight + window.scrollY >= document.body.scrollHeight - 2
  }

  /** 计算当前应高亮的标题 id */
  function computeActive(): string {
    const list = headings.value
    if (list.length === 0) return ''

    const seq = ++computeSeq

    let current = ''
    for (const heading of list) {
      const el = document.getElementById(heading.id)
      if (el === null) continue
      const rect = el.getBoundingClientRect()
      // 标题顶部在阈值线以上（已进入阅读区）→ 记为当前章节
      if (rect.top <= TOC_THRESHOLD_OFFSET) {
        current = heading.id
      } else {
        // 第一个还在阈值线下 → 停在这里
        break
      }
    }

    // ⚠️ 过期计算直接丢弃
    if (seq !== computeSeq) return activeId.value

    // 页面滚到底部时，最后一个标题还没到阈值线 → 高亮最后一个
    // （否则短文章滚到底后高亮会停在空值）
    if (current === '' && list.length > 0 && isAtBottom()) {
      current = list[list.length - 1].id
    }

    return current
  }

  /** 滚动处理 —— 节流 */
  function handleScroll(): void {
    if (throttleTimer !== undefined) return
    throttleTimer = window.setTimeout(() => {
      throttleTimer = undefined
      activeId.value = computeActive()
    }, THROTTLE_MS)
  }

  onMounted(() => {
    window.addEventListener('scroll', handleScroll, { passive: true })
    // ⚠️ 初始就要算一次 —— 深链进页面时 hash 可能已在中间
    activeId.value = computeActive()
  })

  /**
   * 标题列表变化 → 重算
   *
   * ⚠️ `MarkdownView` 是异步渲染的（`ready` 事件在 nextTick 之后），
   *    挂载时算的那次可能还没有任何标题 —— 所以列表变化时要再算一次。
   */
  watch(
    () => headings.value.length,
    () => {
      activeId.value = computeActive()
    },
  )

  onBeforeUnmount(() => {
    window.removeEventListener('scroll', handleScroll)
    if (throttleTimer !== undefined) {
      window.clearTimeout(throttleTimer)
    }
  })

  return { activeId }
}
