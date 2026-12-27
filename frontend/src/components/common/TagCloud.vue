<script setup lang="ts">
import type { TagBrief } from '@/types/blog'
import type { TagMatchMode } from '@/types/enums'

/**
 * 标签云 —— 多选 + AND/OR 模式组
 *
 * ⚠️ **只渲染后端给的标签**，不自己推导哪些标签该显示。
 *
 * ⚠️ **标签用 `<button>` + `aria-pressed`，不是 `<span>` + click** ——
 *    键盘可达（设计基调 §八）。`<span>` 不可聚焦。
 *
 * ⚠️ **点一下是选中 / 取消，不是跳转** —— 标签是多选筛选器。
 */

/** 预设色的类名后缀 */
const COLOR_CLASS: Record<string, string> = {
  default: 'default',
  primary: 'primary',
  success: 'success',
  warning: 'warning',
  danger: 'danger',
  info: 'info',
}

const props = withDefaults(
  defineProps<{
    /** 标签列表 */
    tags: TagBrief[]
    /** 已选中的标签 slug */
    selected: string[]
    /** 组合模式 */
    mode: TagMatchMode
    /** 是否只读 —— 详情页的标签只是链接，不是筛选器 */
    readonly?: boolean
    /** 加载中 */
    loading?: boolean
  }>(),
  {
    readonly: false,
    loading: false,
  },
)

const emit = defineEmits<{
  /** 切换某个标签 */
  toggle: [slug: string]
  /** 切换组合模式 */
  'update:mode': [mode: TagMatchMode]
}>()

/** 某个标签是否已选中 */
function isSelected(tag: TagBrief): boolean {
  return props.selected.includes(tag.slug)
}

/** 点击标签 —— 详情页（readonly）只发 toggle，由页面决定跳列表 */
function handleClick(tag: TagBrief): void {
  emit('toggle', tag.slug)
}

/** 切换模式 —— 只改模式，不动已选标签 */
function onModeChange(value: string | number | boolean | undefined): void {
  if (value === 'and' || value === 'or') {
    emit('update:mode', value)
  }
}
</script>

<template>
  <div class="tag-cloud">
    <!--
      ⚠️ 模式按钮组 —— **在标签云上方**（需求 §3.3.2）
      ⚠️ **只读模式下不渲染** —— 详情页的标签只是链接，不是筛选器
    -->
    <div v-if="!readonly" class="tag-cloud__mode">
      <el-radio-group :model-value="mode" size="small" @update:model-value="onModeChange">
        <el-radio-button value="and">同时包含</el-radio-button>
        <el-radio-button value="or">任一包含</el-radio-button>
      </el-radio-group>
    </div>

    <!-- ⚠️ **标签为空时整个区域不显示**（需求 F-15 第 2 条） -->
    <div v-if="tags.length === 0" class="tag-cloud__empty">
      <span v-if="loading">标签加载中…</span>
    </div>

    <div v-else class="tag-cloud__list" role="group" aria-label="标签筛选">
      <button
        v-for="tag in tags"
        :key="tag.id"
        type="button"
        class="tag-cloud__tag"
        :class="[
          `tag-cloud__tag--${COLOR_CLASS[tag.color] ?? 'default'}`,
          { 'tag-cloud__tag--active': isSelected(tag) },
        ]"
        :aria-pressed="isSelected(tag)"
        @click="handleClick(tag)"
      >
        <span class="tag-cloud__name">{{ tag.name }}</span>
        <span class="tag-cloud__count">{{ tag.articleCount }}</span>
      </button>
    </div>
  </div>
</template>

<style scoped>
.tag-cloud {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.tag-cloud__mode {
  display: flex;
}

.tag-cloud__empty {
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.tag-cloud__list {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

/*
 * 标签 —— 圆角矩形（药丸）。
 * ⚠️ **触控目标 ≥44px**（设计基调 §八）—— 移动端所有可点击元素的要求。
 */
.tag-cloud__tag {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  min-height: 32px;
  padding: 0 var(--space-3);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-sm);
  background-color: var(--color-bg-surface);
  color: var(--color-text-regular);
  font-size: var(--font-size-caption);
  cursor: pointer;
  transition:
    border-color var(--duration-fast) var(--ease-standard),
    background-color var(--duration-fast) var(--ease-standard),
    color var(--duration-fast) var(--ease-standard);
}

.tag-cloud__tag:hover {
  border-color: var(--color-primary-light-5);
}

.tag-cloud__tag:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

/*
 * 选中态 —— **不只靠背景色**：
 * 边框变主色 + 文字加粗 + aria-pressed（需求 §8「颜色非唯一信息」）。
 */
.tag-cloud__tag--active {
  border-color: var(--color-primary);
  background-color: var(--color-primary-light-9);
  color: var(--color-primary);
  font-weight: 600;
}

.tag-cloud__count {
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.tag-cloud__tag--active .tag-cloud__count {
  color: var(--color-primary);
}

/* 预设色 —— 未选中时的色相 */
.tag-cloud__tag--primary {
  border-color: var(--color-primary-light-7);
  color: var(--color-primary);
}

.tag-cloud__tag--success {
  border-color: var(--color-success);
  color: var(--color-public-on-light);
}

.tag-cloud__tag--warning {
  border-color: var(--color-warning);
  color: var(--color-private-on-light);
}

.tag-cloud__tag--danger {
  border-color: var(--color-danger);
  /*
   * ⚠️ **文字色不用 `--color-danger`** ——
   *    #F56C6C 在白底上只有 ~3.1:1，低于 4.5:1。
   *    边框保留红色（色相语义还在），文字换成深色。
   */
  color: var(--color-text-primary);
}

.tag-cloud__tag--info {
  border-color: var(--color-border-strong);
  color: var(--color-text-regular);
}

@media (max-width: 767px) {
  .tag-cloud__tag {
    /* ⚠️ 移动端触控目标 ≥44px */
    min-height: 44px;
  }
}
</style>
