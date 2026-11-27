<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'

/**
 * 回到顶部按钮
 *
 * 滚动超过 400px 后淡入；点击平滑滚回顶部。
 * 用原生 scrollTo 而不是 el-backtop，避免引入额外的组件依赖
 */

/** 是否显示 */
const visible = ref(false)

/** 出现阈值 */
const THRESHOLD = 400

function onScroll(): void {
  visible.value = window.scrollY > THRESHOLD
}

function scrollToTop(): void {
  window.scrollTo({ top: 0, behavior: 'smooth' })
}

onMounted(() => {
  window.addEventListener('scroll', onScroll, { passive: true })
  onScroll()
})

onBeforeUnmount(() => {
  window.removeEventListener('scroll', onScroll)
})
</script>

<template>
  <button
    v-show="visible"
    type="button"
    class="back-to-top"
    aria-label="回到顶部"
    @click="scrollToTop"
  >
    <el-icon><Top /></el-icon>
  </button>
</template>

<style scoped>
.back-to-top {
  position: fixed;
  right: var(--space-5);
  bottom: var(--space-5);
  z-index: 90;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 44px;
  height: 44px;
  border: 1px solid var(--color-border-light);
  border-radius: 50%;
  background-color: var(--color-bg-surface);
  color: var(--color-text-regular);
  font-size: 18px;
  cursor: pointer;
  box-shadow: var(--shadow-2);
  transition:
    color var(--duration-fast) var(--ease-standard),
    border-color var(--duration-fast) var(--ease-standard),
    transform var(--duration-fast) var(--ease-standard);
}

.back-to-top:hover {
  border-color: var(--color-primary);
  color: var(--color-primary);
  transform: translateY(-2px);
}

@media (max-width: 767px) {
  .back-to-top {
    right: var(--space-4);
    bottom: var(--space-4);
  }
}
</style>
