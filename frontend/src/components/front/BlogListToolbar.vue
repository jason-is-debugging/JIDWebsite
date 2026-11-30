<script setup lang="ts">
import { PAGE_SIZE_OPTIONS } from '@/utils/blogFilters'
import type { ArticleSort } from '@/types/enums'

/**
 * 列表页工具栏 —— 排序切换 + 每页条数
 *
 * ⚠️ **组件不自己改筛选状态** —— 只 emit 出去，
 *    由页面调 `useBlogFilters` 改 URL（URL 是唯一真相源）。
 */

withDefaults(
  defineProps<{
    /** 当前排序 */
    sort: ArticleSort
    /** 当前每页条数 */
    size: number
    /** 左侧额外内容插槽 */
    total?: number
  }>(),
  {
    total: undefined,
  },
)

const emit = defineEmits<{
  /** 切换排序 */
  'update:sort': [sort: ArticleSort]
  /** 切换每页条数 */
  'update:size': [size: number]
}>()

/** 排序选项 —— 语义标签，不是方向 */
const SORT_OPTIONS: { value: ArticleSort; label: string }[] = [
  { value: 'latest', label: '最新发布' },
  { value: 'oldest', label: '最早发布' },
  { value: 'hot', label: '最热' },
]

function onSortChange(value: string | number | boolean | undefined): void {
  if (value === 'latest' || value === 'oldest' || value === 'hot') {
    emit('update:sort', value)
  }
}
</script>

<template>
  <div class="blog-list-toolbar">
    <div class="blog-list-toolbar__left">
      <slot name="left">
        <span v-if="total !== undefined" class="blog-list-toolbar__total">共 {{ total }} 篇</span>
      </slot>
    </div>

    <div class="blog-list-toolbar__right">
      <el-radio-group :model-value="sort" size="small" @update:model-value="onSortChange">
        <el-radio-button v-for="opt in SORT_OPTIONS" :key="opt.value" :value="opt.value">
          {{ opt.label }}
        </el-radio-button>
      </el-radio-group>

      <el-select
        :model-value="size"
        size="small"
        class="blog-list-toolbar__size"
        @update:model-value="(v: string | number | boolean | undefined) => emit('update:size', Number(v))"
      >
        <el-option
          v-for="n in PAGE_SIZE_OPTIONS"
          :key="n"
          :value="n"
          :label="`每页 ${n} 条`"
        />
      </el-select>
    </div>
  </div>
</template>

<style scoped>
.blog-list-toolbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  flex-wrap: wrap;
}

.blog-list-toolbar__left {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.blog-list-toolbar__total {
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.blog-list-toolbar__right {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  flex-wrap: wrap;
}

.blog-list-toolbar__size {
  width: 110px;
}

@media (max-width: 767px) {
  .blog-list-toolbar {
    flex-direction: column;
    align-items: stretch;
  }

  .blog-list-toolbar__right {
    justify-content: space-between;
  }
}
</style>
