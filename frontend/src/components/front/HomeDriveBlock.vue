<script setup lang="ts">
import { computed } from 'vue'
import FileIcon from '@/components/common/FileIcon.vue'
import { formatBytes } from '@/utils/driveTree'
import { formatDate } from '@/utils/format'
import type { PublicDriveNode } from '@/types/drive'

/**
 * 首页「最新文件」聚合区块（H-02）
 *
 * ⚠️ 只渲染后端返回的实际公开节点 —— 前端不二次过滤内存。
 * ⚠️ 条数由后台站点配置决定，由页面下传，组件不再截断。
 */

const props = withDefaults(
  defineProps<{
    /** 服务端按实际生效权限剪枝后的公开文件 */
    items: PublicDriveNode[]
    loading?: boolean
    /** 失败文案；非空时显示独立错误态 */
    errorMessage?: string | null
    /** 搜索结果高亮的文件 ID */
    highlightedId?: number | null
  }>(),
  {
    loading: false,
    errorMessage: null,
    highlightedId: null,
  },
)

const emit = defineEmits<{
  /** 点击某个文件 —— 页面跳转网盘并定位 */
  open: [node: PublicDriveNode]
  /** 错误态重试 */
  retry: []
}>()

const isEmpty = computed(() => !props.loading && props.errorMessage === null && props.items.length === 0)
</script>

<template>
  <div class="home-drive">
    <div v-if="loading" class="home-drive__skeleton">
      <span v-for="row in 3" :key="row" class="home-drive__skeleton-row" />
    </div>

    <div v-else-if="errorMessage" class="home-drive__state">
      <p class="home-drive__error">{{ errorMessage }}</p>
      <el-button size="small" @click="emit('retry')">重试</el-button>
    </div>

    <p v-else-if="isEmpty" class="home-drive__empty">网盘里还没有公开文件</p>

    <ul v-else class="home-drive__list">
      <li v-for="file in items" :key="file.id" class="home-drive__item">
        <button
          type="button"
          class="home-drive__button"
          :class="{ 'home-drive__button--on': highlightedId === file.id }"
          @click="emit('open', file)"
        >
          <FileIcon :kind="file.kind" :mime="file.mime" :name="file.name" />
          <span class="home-drive__info">
            <span class="home-drive__name" :title="file.name">{{ file.name }}</span>
            <span class="home-drive__meta">
              {{ formatBytes(file.size) }} · {{ formatDate(file.updatedAt) }}
            </span>
          </span>
        </button>
      </li>
    </ul>
  </div>
</template>

<style scoped>
.home-drive__list {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(220px, 1fr));
  gap: var(--space-3);
}

.home-drive__item {
  min-width: 0;
}

.home-drive__button {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  width: 100%;
  padding: var(--space-3);
  border: 1px solid var(--color-border-lighter);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
  text-align: left;
  cursor: pointer;
}

.home-drive__button:hover,
.home-drive__button--on {
  border-color: var(--color-primary);
}

.home-drive__info {
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.home-drive__name {
  font-size: var(--font-size-body);
  color: var(--color-text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.home-drive__meta {
  margin-top: var(--space-1);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
  font-variant-numeric: tabular-nums;
}

.home-drive__empty,
.home-drive__state {
  padding: var(--space-6) var(--space-4);
  text-align: center;
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.home-drive__state {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-3);
}

.home-drive__error {
  color: var(--color-danger);
}

.home-drive__skeleton {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.home-drive__skeleton-row {
  display: block;
  height: 40px;
  border-radius: var(--radius-sm);
  background-color: var(--color-bg-subtle);
  animation: home-drive-shimmer 1.2s linear infinite;
}

@keyframes home-drive-shimmer {
  0% { opacity: 1; }
  50% { opacity: 0.55; }
  100% { opacity: 1; }
}

@media (max-width: 767px) {
  .home-drive__list {
    grid-template-columns: 1fr;
  }
}
</style>
