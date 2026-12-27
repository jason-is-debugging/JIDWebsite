<script setup lang="ts">
import type { TagColor } from '@/types/enums'

/**
 * 标签预设色选择器
 *
 * ⚠️ **封闭枚举，不是自由取色** —— 数据库里有 CHECK 约束，
 *    不会有前端渲染不出来的颜色。
 *
 * ⚠️ **用下拉而不是色块网格** ——
 *    ① 6 个预设色用文字列表展示最清楚 —— 每个选项显示「色块 + 色名」，
 *       不需要靠眼睛比色；
 *    ② 色块网格在 375px 移动端不好点，且没有文字标签
 *       → 违反「不能只靠颜色」；
 *    ③ 后端 `TagColor` 是枚举（6 个固定值），自由取色超出数据模型。
 */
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

/** 选中的颜色名 —— 下拉的显示文本 */
function onChange(value: string | number | boolean | undefined): void {
  if (typeof value !== 'string') return
  const hit = COLORS.find((c) => c.value === value)
  if (hit === undefined) return
  emit('update:modelValue', hit.value)
}
</script>

<template>
  <el-select
    :model-value="modelValue"
    class="tag-color-picker"
    @update:model-value="onChange"
  >
    <el-option v-for="c in COLORS" :key="c.value" :value="c.value" :label="c.label">
      <!-- ⚠️ **色块 + 色名** —— 色块只是辅助，色名才是可读信息 -->
      <span class="tag-color-picker__option">
        <span class="tag-color-picker__swatch" :class="`tag-color-picker__swatch--${c.value}`" />
        <span>{{ c.label }}</span>
      </span>
    </el-option>
  </el-select>
</template>

<style scoped>
.tag-color-picker {
  width: 100%;
}

.tag-color-picker__option {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
}

.tag-color-picker__swatch {
  display: inline-block;
  width: 14px;
  height: 14px;
  border-radius: var(--radius-sm);
  border: 1px solid var(--color-border);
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
