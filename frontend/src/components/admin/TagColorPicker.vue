<script setup lang="ts">
import type { TagColor } from '@/types/enums'

/**
 * 标签预设色选择器
 *
 * ⚠️ **封闭枚举，不是自由取色** —— 数据库里有 CHECK 约束，
 *    不会有前端渲染不出来的颜色。
 */

/** 六个预设色 */
const COLORS: { value: TagColor; label: string }[] = [
  { value: 'default', label: '默认' },
  { value: 'primary', label: '主色' },
  { value: 'success', label: '成功' },
  { value: 'warning', label: '警告' },
  { value: 'danger', label: '危险' },
  { value: 'info', label: '信息' },
]

defineProps<{
  /** 当前颜色 */
  modelValue: TagColor
}>()

const emit = defineEmits<{
  'update:modelValue': [value: TagColor]
}>()
</script>

<template>
  <div class="tag-color-picker" role="radiogroup" aria-label="标签颜色">
    <button
      v-for="c in COLORS"
      :key="c.value"
      type="button"
      class="tag-color-picker__swatch"
      :class="[
        `tag-color-picker__swatch--${c.value}`,
        { 'tag-color-picker__swatch--active': modelValue === c.value },
      ]"
      role="radio"
      :aria-checked="modelValue === c.value"
      :aria-label="c.label"
      :title="c.label"
      @click="emit('update:modelValue', c.value)"
    />
  </div>
</template>

<style scoped>
.tag-color-picker {
  display: flex;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.tag-color-picker__swatch {
  width: 28px;
  height: 28px;
  border: 2px solid transparent;
  border-radius: var(--radius-sm);
  background-color: var(--color-info-light-9);
  cursor: pointer;
  transition:
    border-color var(--duration-fast) var(--ease-standard),
    transform var(--duration-fast) var(--ease-standard);
}

.tag-color-picker__swatch:hover {
  transform: scale(1.08);
}

.tag-color-picker__swatch:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

/*
 * 选中态 —— **不只靠颜色**：加粗边框 + 内圈。
 * 颜色本身对色觉障碍用户不可靠。
 */
.tag-color-picker__swatch--active {
  border-color: var(--color-text-primary);
  box-shadow: inset 0 0 0 2px var(--color-bg-surface);
}

.tag-color-picker__swatch--default {
  background-color: var(--color-info-light-9);
}

.tag-color-picker__swatch--primary {
  background-color: var(--color-primary);
}

.tag-color-picker__swatch--success {
  background-color: var(--color-success);
}

.tag-color-picker__swatch--warning {
  background-color: var(--color-warning);
}

.tag-color-picker__swatch--danger {
  background-color: var(--color-danger);
}

.tag-color-picker__swatch--info {
  background-color: var(--color-info);
}
</style>
