import { onBeforeUnmount, onMounted, ref, type Ref } from 'vue'

/**
 * 响应式断点判断
 *
 * 用法：const isMobile = useMediaQuery('(max-width: 767px)')
 * 断点统一：移动 <768px，平板 768–1279px，桌面 ≥1280px
 */
export function useMediaQuery(query: string): Ref<boolean> {
  const matches = ref(false)
  let mediaQuery: MediaQueryList | null = null

  function update(event?: MediaQueryListEvent): void {
    matches.value = event ? event.matches : (mediaQuery?.matches ?? false)
  }

  onMounted(() => {
    if (typeof window === 'undefined' || !window.matchMedia) return
    mediaQuery = window.matchMedia(query)
    update()
    mediaQuery.addEventListener('change', update)
  })

  onBeforeUnmount(() => {
    mediaQuery?.removeEventListener('change', update)
  })

  return matches
}
