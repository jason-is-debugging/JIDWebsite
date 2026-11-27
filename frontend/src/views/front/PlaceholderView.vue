<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'

/**
 * 阶段占位页
 * 阶段二（网盘）、阶段三（博客）的页面还没实现，先用这个占位，
 * 让路由和菜单能先跑起来
 */

const route = useRoute()

const stage = computed(() => (route.meta.stage as string) || '后续阶段')
const title = computed(() => (route.meta.title as string) || '功能开发中')
</script>

<template>
  <div class="placeholder-view front-container">
    <div class="placeholder-view__card">
      <el-icon class="placeholder-view__icon"><Tools /></el-icon>
      <h1 class="placeholder-view__title">{{ title }}</h1>
      <p class="placeholder-view__desc">该功能将在{{ stage }}上线，当前阶段先留占位。</p>
      <RouterLink to="/" class="placeholder-view__link">返回首页</RouterLink>
    </div>
  </div>
</template>

<style scoped>
.placeholder-view {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 60vh;
  padding: var(--space-7) var(--space-5);
}

.placeholder-view__card {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-8) var(--space-6);
  border: 1px dashed var(--color-border);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
  text-align: center;
}

.placeholder-view__icon {
  font-size: 40px;
  color: var(--color-text-placeholder);
}

.placeholder-view__title {
  font-size: var(--font-size-h2);
  font-weight: 600;
  line-height: 32px;
}

.placeholder-view__desc {
  font-size: var(--font-size-body-lg);
  color: var(--color-text-secondary);
}

.placeholder-view__link {
  margin-top: var(--space-2);
  font-size: var(--font-size-body);
  color: var(--color-primary);
}
</style>
