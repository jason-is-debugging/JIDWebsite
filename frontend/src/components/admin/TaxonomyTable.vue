<script setup lang="ts">
import { computed, ref } from 'vue'
import type { CategoryAdmin, TagAdmin } from '@/types/blog'

/**
 * 分类 / 标签管理表格 —— **同一个组件两种模式**
 *
 * ⚠️ **合并而不是拆两个组件** —— 两者的列定义有差异但结构同构，
 *    分成两个会重复 160 行。用 `kind` 分支渲染差异列。
 *
 * ⚠️ **泛型化到条目类型** —— 页面侧的 handler 收到的参数类型
 *    跟着 `kind` 走，不用在页面里再断言一次。
 */

export type TaxonomyKind = 'category' | 'tag'

/** 条目 —— 分类有 description / sortOrder，标签有 color */
export type TaxonomyItem = CategoryAdmin | TagAdmin

const props = withDefaults(
  defineProps<{
    /** 条目 */
    items: TaxonomyItem[]
    /** 种类 */
    kind: TaxonomyKind
    /** 加载中 */
    loading?: boolean
    /** 是否支持拖拽排序 */
    sortable?: boolean
  }>(),
  {
    loading: false,
    sortable: false,
  },
)

const emit = defineEmits<{
  /** 编辑 */
  edit: [item: TaxonomyItem]
  /** 删除 */
  remove: [item: TaxonomyItem]
  /** 排序变化 —— 传新的顺序（id 数组） */
  reorder: [orderedIds: number[]]
}>()

/** 是不是分类模式 */
const isCategory = computed(() => props.kind === 'category')

/** 拖拽 —— 只保留文件名，真实顺序在拖拽结束时算 */
const dragIndex = ref<number | null>(null)

/** 拖拽开始 */
function onDragStart(index: number): void {
  dragIndex.value = index
}

/**
 * 拖拽结束 —— 算出新顺序
 *
 * ⚠️ **只发 id 数组** —— 页面负责按新顺序重排（后端需要的是排序值）。
 */
function onDrop(targetIndex: number): void {
  const from = dragIndex.value
  dragIndex.value = null
  if (from === null || from === targetIndex) return

  const ids = props.items.map((i) => i.id)
  const moved = ids.splice(from, 1)[0]
  ids.splice(targetIndex, 0, moved)
  emit('reorder', ids)
}

/**
 * 键盘排序 —— ↑ / ↓ 上下移动
 *
 * ⚠️ **把手可聚焦但不能操作就是残废** ——
 *    键盘用户能把焦点停在把手上，却按不出任何效果。
 *    上下键移动是 HTML 原生 select 的惯例，不用额外按键。
 *
 * ⚠️ **到边界就什么都不做** —— 不发 reorder，
 *    免得页面发一次没有实际变化的请求。
 */
function onHandleKeydown(event: KeyboardEvent, index: number): void {
  const isUp = event.key === 'ArrowUp'
  const isDown = event.key === 'ArrowDown'
  if (!isUp && !isDown) return

  event.preventDefault()

  const target = isUp ? index - 1 : index + 1
  if (target < 0 || target >= props.items.length) return

  const ids = props.items.map((i) => i.id)
  const moved = ids.splice(index, 1)[0]
  ids.splice(target, 0, moved)
  emit('reorder', ids)
}
</script>

<template>
  <div class="taxonomy-table">
    <el-table v-loading="loading" :data="items" class="taxonomy-table__table">
      <!-- ⚠️ 拖拽把手 —— 只有分类能拖 -->
      <el-table-column v-if="sortable" label="" width="44">
        <template #default="{ $index }: { $index: number }">
          <span
            class="taxonomy-table__handle"
            draggable="true"
            role="button"
            tabindex="0"
            aria-label="拖拽排序"
            @dragstart="onDragStart($index)"
            @dragover.prevent
            @drop="onDrop($index)"
            @keydown="onHandleKeydown($event, $index)"
          >
            <el-icon><Rank /></el-icon>
          </span>
        </template>
      </el-table-column>

      <el-table-column label="名称" min-width="160">
        <template #default="{ row }: { row: CategoryAdmin | TagAdmin }">
          <span class="taxonomy-table__name">{{ row.name }}</span>
        </template>
      </el-table-column>

      <el-table-column label="别名" min-width="140">
        <template #default="{ row }: { row: CategoryAdmin | TagAdmin }">
          <span class="taxonomy-table__slug">{{ row.slug }}</span>
        </template>
      </el-table-column>

      <!-- ⚠️ 分类有描述与排序值，标签没有 -->
      <el-table-column v-if="isCategory" label="描述" min-width="160">
        <template #default="{ row }: { row: CategoryAdmin | TagAdmin }">
          <span class="taxonomy-table__desc">
            {{ (row as CategoryAdmin).description ?? '—' }}
          </span>
        </template>
      </el-table-column>

      <!-- ⚠️ 标签有颜色，分类没有 -->
      <el-table-column v-else label="颜色" width="100">
        <template #default="{ row }: { row: CategoryAdmin | TagAdmin }">
          <span
            class="taxonomy-table__color"
            :class="`taxonomy-table__color--${(row as TagAdmin).color}`"
          >
            {{ (row as TagAdmin).color }}
          </span>
        </template>
      </el-table-column>

      <el-table-column label="公开" width="80">
        <template #default="{ row }: { row: CategoryAdmin | TagAdmin }">
          {{ row.articleCount }}
        </template>
      </el-table-column>

      <el-table-column label="全部" width="80">
        <template #default="{ row }: { row: CategoryAdmin | TagAdmin }">
          {{ row.articleCountAll ?? 0 }}
        </template>
      </el-table-column>

      <!-- ⚠️ 分类有排序值列，标签没有 -->
      <el-table-column v-if="isCategory" label="排序" width="80">
        <template #default="{ row }: { row: CategoryAdmin | TagAdmin }">
          {{ (row as CategoryAdmin).sortOrder }}
        </template>
      </el-table-column>

      <el-table-column label="操作" width="140" fixed="right">
        <template #default="{ row }: { row: CategoryAdmin | TagAdmin }">
          <div class="taxonomy-table__actions">
            <el-button link type="primary" size="small" @click="emit('edit', row)">编辑</el-button>
            <el-button link type="danger" size="small" @click="emit('remove', row)">删除</el-button>
          </div>
        </template>
      </el-table-column>
    </el-table>

    <!--
      ⚠️ **移动端：表格 → 卡片列表** ——
         375px 下表格必然溢出。分类的拖拽把手在移动端隐藏
         （HTML5 拖放在触屏上不可靠，iOS Safari 不支持），
         键盘排序仍可用（把手的 ↑ / ↓ 键）。
    -->
    <ul v-if="items.length > 0" class="taxonomy-table__cards">
      <li v-for="item in items" :key="item.id" class="taxonomy-table__card">
        <span class="taxonomy-table__name">{{ item.name }}</span>
        <span class="taxonomy-table__slug">{{ item.slug }}</span>

        <!-- ⚠️ **分类有描述，标签没有** —— 用 kind 分支 -->
        <p v-if="isCategory && (item as CategoryAdmin).description" class="taxonomy-table__desc">
          {{ (item as CategoryAdmin).description }}
        </p>

        <p class="taxonomy-table__card-stats">
          公开 {{ item.articleCount }} · 全部 {{ item.articleCountAll ?? 0 }}
        </p>

        <div class="taxonomy-table__actions">
          <el-button link type="primary" size="small" @click="emit('edit', item)">编辑</el-button>
          <el-button link type="danger" size="small" @click="emit('remove', item)">删除</el-button>
        </div>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.taxonomy-table {
  width: 100%;
}

.taxonomy-table__table {
  width: 100%;
}

.taxonomy-table__handle {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: grab;
  color: var(--color-text-placeholder);
}

.taxonomy-table__handle:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
  border-radius: var(--radius-sm);
}

.taxonomy-table__name {
  font-weight: 500;
  color: var(--color-text-primary);
}

.taxonomy-table__slug,
.taxonomy-table__desc {
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
  overflow-wrap: anywhere;
}

.taxonomy-table__color {
  font-size: var(--font-size-micro);
  padding: 1px var(--space-2);
  border-radius: var(--radius-sm);
  background-color: var(--color-info-light-9);
  color: var(--color-text-regular);
}

.taxonomy-table__color--primary {
  background-color: var(--color-primary-light-9);
  color: var(--color-primary);
}

.taxonomy-table__color--success {
  background-color: var(--color-success-light-9);
  color: var(--color-public-on-light);
}

.taxonomy-table__color--warning {
  background-color: var(--color-warning-light-9);
  color: var(--color-private-on-light);
}

.taxonomy-table__color--danger {
  background-color: var(--color-danger-light-9);
  /* ⚠️ **同 `.tag-color-danger`** —— `--color-danger` 在浅红底上只有 ~2.9:1 */
  color: var(--color-text-primary);
}

.taxonomy-table__actions {
  display: flex;
  gap: var(--space-1);
}

/* 移动端卡片 —— 桌面端不渲染 */
.taxonomy-table__cards {
  display: none;
  margin: 0;
  padding: 0;
  list-style: none;
}

.taxonomy-table__card {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  padding: var(--space-3);
  margin-bottom: var(--space-3);
  border: 1px solid var(--color-border-light);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
}

.taxonomy-table__card-stats {
  margin: var(--space-1) 0 0;
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

@media (max-width: 767px) {
  .taxonomy-table__table {
    display: none;
  }

  .taxonomy-table__cards {
    display: block;
  }
}
</style>
