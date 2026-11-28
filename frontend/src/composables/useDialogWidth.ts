import { computed, type ComputedRef } from 'vue'
import { useMediaQuery } from '@/composables/useMediaQuery'

/**
 * 对话框宽度 —— 移动端全屏，桌面端固定宽度
 *
 * ## 为什么要有这个 composable
 *
 * UI 设计 §6.2 响应式速查表：「弹窗 | 居中 480/560px | **全屏**」。
 * 480px 的弹窗在 375px 视口下必然溢出，删除确认框的「确认删除」按钮
 * 还会被挤到一屏之外。
 *
 * 网盘后台有 5 个弹窗（新建/重命名、移动、删除、上传、批量权限），
 * 每个都写一遍 `isMobile ? '100%' : '480px'` 就是**同一段响应式判断抄 5 遍** ——
 * 断点以后要改就得改 5 个地方。这里收口一次。
 *
 * ## 为什么不用纯 CSS
 *
 * `el-dialog` 的 `width` 是内联样式，CSS 覆盖要写 `:deep()` + `!important`，
 * 比直接算一个字符串更绕。计算一次宽度传进去是最直白的做法。
 */

/** 移动端弹窗宽度 —— 全屏 */
const MOBILE_WIDTH = '100%'

/**
 * @param desktopWidth 桌面端固定宽度（如 '480px'）
 * @returns 传给 `el-dialog` 的 `width` —— 移动端 '100%'，桌面端原样
 */
export function useDialogWidth(desktopWidth: string): ComputedRef<string> {
  const isMobile = useMediaQuery('(max-width: 767px)')
  return computed(() => (isMobile.value ? MOBILE_WIDTH : desktopWidth))
}
