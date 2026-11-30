<script setup lang="ts">
import type { Visibility } from '@/types/enums'

/**
 * 博客可见性标记
 *
 * ⚠️ **不与 `PermissionTag` 合并** —— `PermissionTag` 的 variant 是
 *    `public/private/inherit/blocked`（网盘语义），博客是 `public/private/draft`，
 *    `draft` 在网盘里不存在。两个组件各管各的语义。
 *
 * ⚠️ **图标 + 文字 + 颜色三重编码** —— 设计基调的无障碍要求：
 *    只靠颜色区分对色觉障碍用户不友好。
 */

/** 每种可见性的呈现 */
const META: Record<Visibility, { label: string; icon: string; className: string }> = {
  public: { label: '公开', icon: 'View', className: 'visibility-tag--public' },
  private: { label: '私有', icon: 'Lock', className: 'visibility-tag--private' },
  // ⚠️ 草稿图标用 EditPen —— 与网盘的 Share 区分（设计基调 D29）
  draft: { label: '草稿', icon: 'EditPen', className: 'visibility-tag--draft' },
}

withDefaults(
  defineProps<{
    /** 可见性 */
    visibility: Visibility
    /** 尺寸 */
    size?: 'sm' | 'md'
  }>(),
  {
    size: 'sm',
  },
)
</script>

<template>
  <span class="visibility-tag" :class="[META[visibility].className, `visibility-tag--${size}`]">
    <el-icon class="visibility-tag__icon">
      <component :is="META[visibility].icon" />
    </el-icon>
    <span class="visibility-tag__label">{{ META[visibility].label }}</span>
  </span>
</template>

<style scoped>
.visibility-tag {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  padding: 0 var(--space-2);
  border-radius: var(--radius-sm);
  font-size: var(--font-size-micro);
  line-height: var(--line-height-micro);
  white-space: nowrap;
}

.visibility-tag--sm {
  padding: 1px var(--space-2);
}

.visibility-tag--md {
  padding: var(--space-1) var(--space-3);
  font-size: var(--font-size-caption);
}

.visibility-tag__icon {
  font-size: 12px;
}

/* 公开 —— 绿 */
.visibility-tag--public {
  background-color: var(--color-success-light-9);
  color: var(--color-public-on-light);
}

/* 私有 —— 橙 */
.visibility-tag--private {
  background-color: var(--color-warning-light-9);
  color: var(--color-private-on-light);
}

/* 草稿 —— 灰 */
.visibility-tag--draft {
  background-color: var(--color-info-light-9);
  color: var(--color-draft-on-light);
}
</style>
