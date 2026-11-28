<script setup lang="ts">
import { computed } from 'vue'
import FileIcon from '@/components/common/FileIcon.vue'
import { formatBytes } from '@/utils/driveTree'
import { formatDate } from '@/utils/format'
import type { PublicDriveNode } from '@/types/drive'

/**
 * 首页「网盘」聚合区块
 *
 * 只显示根目录下的**文件**（跳过目录）—— 首页是概览，不该让人在首页里钻目录。
 *
 * ⚠️ **失败必须静默** —— 首页的网盘区块是锦上添花，
 *    它挂了不该影响首页其余部分。
 *
 * ⚠️ 访客侧**不出现任何权限 UI**（UI 决策 D4）。
 */

const props = defineProps<{
  /** 根目录下的可见条目 */
  items: PublicDriveNode[]
  /** 加载中 */
  loading?: boolean
}>()

/** 首页只展示文件，最多 6 个 */
const MAX_COUNT = 6

/** 展示用的文件列表 */
const files = computed(() =>
  props.items.filter((i) => i.kind === 'file').slice(0, MAX_COUNT),
)

/** 没有文件时是不是空态 */
const isEmpty = computed(() => !props.loading && props.items.length === 0)
</script>

<template>
  <div class="home-drive">
    <!-- 加载中 -->
    <div v-if="loading" class="home-drive__skeleton">
      <span v-for="row in 3" :key="row" class="home-drive__skeleton-row" />
    </div>

    <!-- 空态 -->
    <p v-else-if="isEmpty" class="home-drive__empty">网盘里还没有公开文件</p>

    <!-- 文件列表 -->
    <ul v-else class="home-drive__list">
      <li v-for="file in files" :key="file.id" class="home-drive__item">
        <FileIcon :kind="file.kind" :mime="file.mime" :name="file.name" />
        <div class="home-drive__info">
          <p class="home-drive__name" :title="file.name">{{ file.name }}</p>
          <p class="home-drive__meta">
            {{ formatBytes(file.size) }} · {{ formatDate(file.updatedAt) }}
          </p>
        </div>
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
  display: flex;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-3);
  border: 1px solid var(--color-border-lighter);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
}

.home-drive__info {
  min-width: 0;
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

.home-drive__empty {
  padding: var(--space-6) var(--space-4);
  text-align: center;
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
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
  0% {
    opacity: 1;
  }
  50% {
    opacity: 0.55;
  }
  100% {
    opacity: 1;
  }
}

@media (max-width: 767px) {
  .home-drive__list {
    grid-template-columns: 1fr;
  }
}
</style>
