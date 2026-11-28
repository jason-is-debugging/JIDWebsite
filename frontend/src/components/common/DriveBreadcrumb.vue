<script setup lang="ts">
import type { DriveAncestor } from '@/types/drive'

/**
 * 网盘面包屑 —— 访客 / 后台共用
 *
 * 数据源：
 * - 访客：`GET /api/drive/nodes/{id}` 的 ancestors（契约 §4.5）
 * - 后台：`GET /api/admin/drive/nodes/{id}` 的 ancestors
 *
 * ⚠️ **不靠树缓存向上拼** —— 访客树是懒加载的，深链时缓存不完整。
 */

const props = defineProps<{
  /** 祖先链，从根到直接父节点，不含自身 */
  ancestors: DriveAncestor[]
  /** 当前目录名 —— 面包屑最后一环 */
  currentName: string
}>()

const emit = defineEmits<{
  /** 点击某一级 —— 由页面层决定跳到哪 */
  navigate: [id: number]
}>()
</script>

<template>
  <!-- 面包屑是全站唯一允许横向滚动的容器（UI 设计 §八） -->
  <nav class="drive-breadcrumb" aria-label="面包屑">
    <button
      v-for="item in props.ancestors"
      :key="item.id"
      type="button"
      class="drive-breadcrumb__link"
      @click="emit('navigate', item.id)"
    >
      {{ item.name }}
    </button>

    <span v-if="props.ancestors.length > 0" class="drive-breadcrumb__sep" aria-hidden="true">›</span>

    <span class="drive-breadcrumb__current" aria-current="page">{{ props.currentName }}</span>
  </nav>
</template>

<style scoped>
.drive-breadcrumb {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  height: 44px;
  flex-shrink: 0;
  padding: 0 var(--space-5);
  background-color: var(--color-bg-surface);
  border-bottom: 1px solid var(--color-border-lighter);
  /* 路径很长时横向滚动，不换行、不加省略号（省略号会隐藏信息） */
  overflow-x: auto;
  white-space: nowrap;
  font-size: var(--font-size-caption);
  line-height: var(--line-height-caption);
}

.drive-breadcrumb__link {
  flex-shrink: 0;
  border: none;
  background: none;
  padding: 0;
  font-size: inherit;
  color: var(--color-text-secondary);
  cursor: pointer;
}

.drive-breadcrumb__link:hover {
  color: var(--color-primary);
}

.drive-breadcrumb__sep {
  flex-shrink: 0;
  color: var(--color-text-placeholder);
}

.drive-breadcrumb__current {
  flex-shrink: 0;
  color: var(--color-text-primary);
  font-weight: 500;
}

@media (max-width: 767px) {
  .drive-breadcrumb {
    padding: 0 var(--space-4);
  }
}
</style>
