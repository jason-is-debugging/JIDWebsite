<script setup lang="ts">
import { computed } from 'vue'
import VisibilityTag from '@/components/common/VisibilityTag.vue'
import { formatDateTime } from '@/utils/format'
import type { Article } from '@/types/blog'

/**
 * 后台文章表格 —— 多选 + 可见性列 + 操作列
 *
 * ⚠️ **草稿行不加整行底色** —— 整行底色会让「行内有一行是特殊状态」
 *    的判断依赖扫视整行，而且和「选中行」的高亮位撞。
 *    可见性标签（图标 + 文字 + 颜色三重编码）已经说清楚了。
 *
 * ⚠️ **组件不自己发请求** —— 操作通过 `action` 事件抛给页面。
 */

/** 行内操作的动作 */
export type ArticleRowAction =
  | 'edit'
  | 'visibility'
  | 'top'
  | 'delete'
  | 'reset-views'

const props = withDefaults(
  defineProps<{
    /** 文章列表 */
    items: Article[]
    /** 已选中的文章 id */
    selectedIds: number[]
    /** 加载中 */
    loading?: boolean
    /** 可见性角标 —— 不受筛选影响 */
    counts?: { all: number; public: number; private: number; draft: number } | null
  }>(),
  {
    loading: false,
    counts: null,
  },
)

const emit = defineEmits<{
  /** 选中项变化 */
  'selection-change': [ids: number[]]
  /** 行内操作 */
  action: [article: Article, action: ArticleRowAction]
}>()

/** 表格行的 key */
function rowKey(row: Article): number {
  return row.id
}

/** 表格数据 —— 加一个用于展开行的标记 */
const tableData = computed(() => props.items)

/** 切换置顶的提示文案 */
function topLabel(article: Article): string {
  return article.isTop ? '取消置顶' : '置顶'
}

/**
 * 移动端卡片的勾选
 *
 * ⚠️ **移动端卡片没有 `el-table` 的 selection-change** ——
 *    复选框在这里单独处理，但走同一个 `selection-change` emit，
 *    页面侧不需要区分两种形态。
 */
function toggleCard(article: Article, checked: boolean): void {
  const ids = checked
    ? [...props.selectedIds, article.id]
    : props.selectedIds.filter((id) => id !== article.id)
  emit('selection-change', ids)
}
</script>

<template>
  <div class="article-admin-table">
    <!--
      ⚠️ **角标用 `counts`** —— 它不受筛选影响
      ⚠️ **「共 N 篇」用 `pagination.total`** —— 它受筛选影响
    -->
    <div v-if="counts !== null" class="article-admin-table__counts">
      <span class="article-admin-table__count">全部 {{ counts.all }}</span>
      <span class="article-admin-table__count">公开 {{ counts.public }}</span>
      <span class="article-admin-table__count">私有 {{ counts.private }}</span>
      <span class="article-admin-table__count">草稿 {{ counts.draft }}</span>
    </div>

    <el-table
      v-loading="loading"
      :data="tableData"
      :row-key="rowKey"
      class="article-admin-table__table"
      @selection-change="(rows: unknown) => emit('selection-change', (rows as Article[]).map((r) => r.id))"
    >
      <el-table-column type="selection" width="44" />

      <el-table-column label="标题" min-width="220">
        <template #default="{ row }: { row: Article }">
          <div class="article-admin-table__title-cell">
            <!-- ⚠️ 长标题省略 + title 属性（需求 M-01 第 4 条） -->
            <span class="article-admin-table__title" :title="row.title">{{ row.title }}</span>
            <el-tag v-if="row.isTop" size="small" type="primary" effect="plain">置顶</el-tag>
          </div>
        </template>
      </el-table-column>

      <el-table-column label="分类" width="120">
        <template #default="{ row }: { row: Article }">
          <span v-if="row.category !== null">{{ row.category.name }}</span>
          <span v-else class="article-admin-table__muted">未分类</span>
        </template>
      </el-table-column>

      <el-table-column label="标签" min-width="140">
        <template #default="{ row }: { row: Article }">
          <span v-if="row.tags.length > 0" class="article-admin-table__tags">
            <span v-for="tag in row.tags" :key="tag.id" class="article-admin-table__tag">
              #{{ tag.name }}
            </span>
          </span>
          <span v-else class="article-admin-table__muted">—</span>
        </template>
      </el-table-column>

      <el-table-column label="可见性" width="90">
        <template #default="{ row }: { row: Article }">
          <VisibilityTag :visibility="row.visibility" />
        </template>
      </el-table-column>

      <el-table-column label="阅读量" width="80" prop="viewCount" />

      <el-table-column label="发布时间" width="150">
        <template #default="{ row }: { row: Article }">
          <span v-if="row.publishedAt !== null">{{ formatDateTime(row.publishedAt) }}</span>
          <span v-else class="article-admin-table__muted">—</span>
        </template>
      </el-table-column>

      <el-table-column label="更新时间" width="150">
        <template #default="{ row }: { row: Article }">
          {{ formatDateTime(row.updatedAt) }}
        </template>
      </el-table-column>

      <el-table-column label="操作" width="200" fixed="right">
        <template #default="{ row }: { row: Article }">
          <div class="article-admin-table__actions">
            <el-button link type="primary" size="small" @click="emit('action', row, 'edit')">
              编辑
            </el-button>
            <el-button
              link
              type="primary"
              size="small"
              @click="emit('action', row, 'visibility')"
            >
              可见性
            </el-button>
            <el-button link type="primary" size="small" @click="emit('action', row, 'top')">
              {{ topLabel(row) }}
            </el-button>
            <el-button link type="primary" size="small" @click="emit('action', row, 'reset-views')">
              清零阅读
            </el-button>
            <el-button link type="danger" size="small" @click="emit('action', row, 'delete')">
              删除
            </el-button>
          </div>
        </template>
      </el-table-column>
    </el-table>

    <!--
      ⚠️ **移动端：表格 → 卡片列表** ——
         沿用阶段二网盘管理页的做法（条件渲染，不是 CSS 硬改 `<table>`——
         结构差异太大，硬改容易漏）。
         375px 下表格必然横向溢出。
    -->
    <ul v-if="items.length > 0" class="article-admin-table__cards">
      <li
        v-for="article in items"
        :key="article.id"
        class="article-admin-table__card"
        :class="{ 'article-admin-table__card--on': selectedIds.includes(article.id) }"
      >
        <div class="article-admin-table__card-head">
          <el-checkbox
            :model-value="selectedIds.includes(article.id)"
            @change="(v: unknown) => toggleCard(article, Boolean(v))"
          />
          <span class="article-admin-table__title" :title="article.title">{{ article.title }}</span>
          <el-tag v-if="article.isTop" size="small" type="primary" effect="plain">置顶</el-tag>
        </div>

        <!-- ⚠️ **可见性标记与分类同一行** —— 后台卡片只有一行标记，不存在撑破 -->
        <div class="article-admin-table__card-meta">
          <VisibilityTag :visibility="article.visibility" />
          <span v-if="article.category !== null">{{ article.category.name }}</span>
          <span v-else class="article-admin-table__muted">未分类</span>
        </div>

        <div v-if="article.tags.length > 0" class="article-admin-table__tags">
          <span v-for="tag in article.tags" :key="tag.id" class="article-admin-table__tag">
            #{{ tag.name }}
          </span>
        </div>

        <p class="article-admin-table__card-stats">
          {{ article.viewCount }} 阅读
          <span v-if="article.publishedAt !== null">· {{ formatDateTime(article.publishedAt) }}</span>
        </p>

        <!--
          ⚠️ **5 个操作放不下** —— 保留「编辑」「删除」两个文字按钮，
             其余（可见性 / 置顶 / 清零阅读）收进 `⋯` 下拉菜单。
        -->
        <div class="article-admin-table__card-actions" @click.stop>
          <el-button link type="primary" size="small" @click="emit('action', article, 'edit')">
            编辑
          </el-button>
          <el-button link type="danger" size="small" @click="emit('action', article, 'delete')">
            删除
          </el-button>

          <el-dropdown trigger="click" @command="(cmd: string) => emit('action', article, cmd as ArticleRowAction)">
            <el-button link size="small">⋯</el-button>
            <template #dropdown>
              <el-dropdown-menu>
                <el-dropdown-item command="visibility">可见性</el-dropdown-item>
                <el-dropdown-item command="top">{{ topLabel(article) }}</el-dropdown-item>
                <el-dropdown-item command="reset-views">清零阅读</el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
        </div>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.article-admin-table {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.article-admin-table__counts {
  display: flex;
  gap: var(--space-4);
  flex-wrap: wrap;
}

.article-admin-table__count {
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.article-admin-table__table {
  width: 100%;
}

.article-admin-table__title-cell {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.article-admin-table__title {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.article-admin-table__muted {
  color: var(--color-text-placeholder);
}

.article-admin-table__tags {
  display: inline-flex;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.article-admin-table__tag {
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.article-admin-table__actions {
  display: flex;
  gap: var(--space-1);
  flex-wrap: wrap;
}

/* 移动端卡片 —— 桌面端不渲染 */
.article-admin-table__cards {
  display: none;
  margin: 0;
  padding: 0;
  list-style: none;
}

.article-admin-table__card {
  padding: var(--space-3);
  margin-bottom: var(--space-3);
  border: 1px solid var(--color-border-light);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
}

.article-admin-table__card--on {
  border-color: var(--color-primary);
}

.article-admin-table__card-head {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.article-admin-table__card-head .article-admin-table__title {
  flex: 1;
  /* ⚠️ **移动端标题可换行** —— 省略会让管理员读不到标题 */
  white-space: normal;
  overflow-wrap: anywhere;
}

.article-admin-table__card-meta {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-top: var(--space-2);
  font-size: var(--font-size-caption);
  color: var(--color-text-regular);
}

.article-admin-table__card-stats {
  margin: var(--space-2) 0 0;
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.article-admin-table__card-actions {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  margin-top: var(--space-2);
}

@media (max-width: 767px) {
  .article-admin-table__table {
    display: none;
  }

  .article-admin-table__cards {
    display: block;
  }

  /* ⚠️ **角标横向滚动，不换行** —— 375px 下换行会占掉半屏 */
  .article-admin-table__counts {
    flex-wrap: nowrap;
    overflow-x: auto;
  }
}
</style>
