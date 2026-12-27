<script setup lang="ts">
import { onErrorCaptured, ref } from 'vue'
import ServerErrorView from '@/views/front/ServerErrorView.vue'

/**
 * 应用错误兜底（O-04）
 *
 * ⚠️ 组件渲染异常时降级到友好提示页，不把 Vue 的堆栈暴露给访客。
 */
const failed = ref(false)

onErrorCaptured(() => {
  failed.value = true
  return false
})
</script>

<template>
  <ServerErrorView v-if="failed" />
  <RouterView v-else />
</template>
