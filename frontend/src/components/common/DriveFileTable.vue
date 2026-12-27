<script setup lang="ts">
import { computed } from 'vue'
import FileIcon from '@/components/common/FileIcon.vue'
import { buildDownloadUrl, resolveApiPath } from '@/api/drive'
import { formatBytes } from '@/utils/driveTree'
import { formatDateTime } from '@/utils/format'
import type { PublicDriveNode } from '@/types/drive'

/**
 * 访客网盘内容表
 *
 * ⚠️ **用语义化 `<table>`，不用 el-table**（UI 决策 D13）：
 *    访客表格只有 3 列、只读、无排序、无多选，el-table 的固定表头与选择列是纯负担。
 *    移动端条件渲染成卡片（结构差异大，改样式容易漏）。
 *
 * ⚠️ **访客侧不出现任何权限 UI**（决策 D4）：
 *    响应里没有 permission 字段，显示灰色不可点节点等于泄露私有目录的存在。
 */

const props = withDefaults(
  defineProps<{
    /** 当前目录的内容条目 */
    items: PublicDriveNode[]
    /** 空态类型 —— 决定文案 */
    emptyKind?: 'root' | 'dir' | 'pruned'
    /** 高亮的文件 ID —— 搜索 / 首页跳转定位用 */
    highlightedId?: number | null
  }>(),
  {
    emptyKind: 'dir',
    highlightedId: null,
  },
)

const emit = defineEmits<{
  /** 点击条目 —— 目录进入 / 文件由页面层处理 */
  enter: [node: PublicDriveNode]
  /** 行内操作 —— 预览 */
  action: [node: PublicDriveNode, action: 'preview']
}>()

/** 空态文案 —— UI 设计 §3.5 */
const emptyText = computed(() => {
  if (props.emptyKind === 'root') {
    return { title: '这里还没有公开文件', desc: '站点还没有上传任何可公开的内容。' }
  }
  if (props.emptyKind === 'pruned') {
    // ⚠️ 剪枝后为空 —— 子节点存在但全私有，措辞要说「没有可公开的内容」
    //    而不是「目录是空的」（后者暗示目录本身是空的，与事实不符）
    return { title: '此目录下没有可公开的内容', desc: '里面的内容没有对外开放。' }
  }
  return { title: '此目录为空', desc: '里面暂时没有可下载的文件。' }
})

/**
 * 下载地址
 *
 * ⚠️ 走原生 `<a>` 而不是 axios —— `responseType: 'blob'` 会把 100MB 文件读进内存，
 *    违反项目规则「上传下载必须流式处理」（UI 决策 D12）。
 *
 * ⚠️ `download_url` / `content_url` 已含 `/api` 前缀，只补 origin，不拼 baseURL。
 */
function downloadHref(node: PublicDriveNode): string {
  return resolveApiPath(buildDownloadUrl(node.id))
}
</script>

<template>
  <div class="drive-file-table">
    <!-- 桌面：语义化表格 -->
    <table v-if="items.length > 0" class="drive-file-table__table">
      <thead>
        <tr>
          <th scope="col" class="drive-file-table__th">名称</th>
          <th scope="col" class="drive-file-table__th drive-file-table__th--size">大小</th>
          <th scope="col" class="drive-file-table__th drive-file-table__th--time">修改时间</th>
          <th scope="col" class="drive-file-table__th drive-file-table__th--act">操作</th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="node in items"
          :key="node.id"
          class="drive-file-table__row"
          :class="{ 'drive-file-table__row--on': highlightedId === node.id }"
          @dblclick="emit('enter', node)"
        >
          <td class="drive-file-table__td">
            <button
              type="button"
              class="drive-file-table__name"
              :title="node.name"
              @click="emit('enter', node)"
            >
              <FileIcon :kind="node.kind" :mime="node.mime" :name="node.name" />
              <span class="drive-file-table__name-text">{{ node.name }}</span>
            </button>
          </td>
          <td class="drive-file-table__td drive-file-table__td--size">
            {{ node.kind === 'dir' ? '—' : formatBytes(node.size) }}
          </td>
          <td class="drive-file-table__td drive-file-table__td--time">
            {{ formatDateTime(node.updatedAt) }}
          </td>
          <td class="drive-file-table__td drive-file-table__td--act">
            <el-button
              v-if="node.kind === 'file'"
              link
              type="primary"
              size="small"
              @click="emit('action', node, 'preview')"
            >
              预览
            </el-button>
            <a
              v-if="node.kind === 'file'"
              class="drive-file-table__download"
              :href="downloadHref(node)"
              :download="node.name"
              target="_blank"
              rel="noopener"
            >
              下载
            </a>
            <span v-else class="drive-file-table__placeholder">—</span>
          </td>
        </tr>
      </tbody>
    </table>

    <!-- 移动端：卡片列表 -->
    <ul v-if="items.length > 0" class="drive-file-table__cards">
      <li
        v-for="node in items"
        :key="node.id"
        class="drive-file-table__card"
        :class="{ 'drive-file-table__card--on': highlightedId === node.id }"
      >
        <div class="drive-file-table__card-name">
          <FileIcon :kind="node.kind" :mime="node.mime" :name="node.name" />
          <button
            type="button"
            class="drive-file-table__name-text"
            :title="node.name"
            @click="emit('enter', node)"
          >
            {{ node.name }}
          </button>
        </div>
        <p class="drive-file-table__card-meta">
          {{ node.kind === 'dir' ? '文件夹' : formatBytes(node.size) }} ·
          {{ formatDateTime(node.updatedAt) }}
        </p>
        <!-- 下载按钮常驻 —— 移动端没有 hover -->
        <div class="drive-file-table__card-actions">
          <el-button
            v-if="node.kind === 'file'"
            link
            type="primary"
            size="small"
            @click="emit('action', node, 'preview')"
          >
            预览
          </el-button>
          <a
            v-if="node.kind === 'file'"
            class="drive-file-table__card-download"
            :href="downloadHref(node)"
            :download="node.name"
            target="_blank"
            rel="noopener"
          >
            下载
          </a>
        </div>
      </li>
    </ul>

    <!-- 空态 -->
    <div v-if="items.length === 0" class="drive-file-table__empty">
      <el-icon class="drive-file-table__empty-icon"><Folder /></el-icon>
      <p class="drive-file-table__empty-title">{{ emptyText.title }}</p>
      <p class="drive-file-table__empty-desc">{{ emptyText.desc }}</p>
    </div>
  </div>
</template>

<style scoped>
.drive-file-table {
  width: 100%;
}

.drive-file-table__table {
  width: 100%;
  border-collapse: collapse;
}

.drive-file-table__th {
  height: 32px;
  padding: 0 var(--space-3);
  background-color: var(--color-bg-subtle);
  border-bottom: 1px solid var(--color-border-light);
  font-size: var(--font-size-caption);
  font-weight: 500;
  color: var(--color-text-regular);
  text-align: left;
}

.drive-file-table__th--size {
  width: 110px;
}

.drive-file-table__th--time {
  width: 160px;
}

.drive-file-table__th--act {
  width: 90px;
  text-align: right;
}

.drive-file-table__td {
  height: 40px;
  padding: 0 var(--space-3);
  border-bottom: 1px solid var(--color-border-lighter);
  font-size: var(--font-size-body);
  color: var(--color-text-regular);
}

.drive-file-table__td--size,
.drive-file-table__td--time {
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
  /* 数字对齐，避免列表跳动 */
  font-variant-numeric: tabular-nums;
}

.drive-file-table__td--act {
  text-align: right;
}

.drive-file-table__row--on .drive-file-table__td,
.drive-file-table__card--on {
  background-color: var(--color-primary-light-9);
}

.drive-file-table__card-actions {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  margin-top: var(--space-2);
}

.drive-file-table__name {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  max-width: 100%;
  border: none;
  background: none;
  padding: 0;
  font-size: inherit;
  color: var(--color-text-primary);
  cursor: pointer;
  text-align: left;
}

.drive-file-table__name-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.drive-file-table__download {
  font-size: var(--font-size-caption);
  color: var(--color-primary);
}

.drive-file-table__download:hover {
  text-decoration: underline;
}

.drive-file-table__placeholder {
  color: var(--color-text-placeholder);
}

/* 移动端：卡片列表 */
.drive-file-table__cards {
  display: none;
}

.drive-file-table__card {
  padding: var(--space-3);
  margin-bottom: var(--space-3);
  border: 1px solid var(--color-border-light);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
}

.drive-file-table__card-name {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.drive-file-table__card-meta {
  margin-top: var(--space-1);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
  font-variant-numeric: tabular-nums;
}

.drive-file-table__card-download {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: 44px;
  margin-top: var(--space-2);
  padding: 0 var(--space-3);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  font-size: var(--font-size-caption);
  color: var(--color-primary);
}

/* 空态 */
.drive-file-table__empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-8) var(--space-4);
  text-align: center;
}

.drive-file-table__empty-icon {
  font-size: 40px;
  color: var(--color-text-placeholder);
}

.drive-file-table__empty-title {
  font-size: var(--font-size-body-lg);
  font-weight: 600;
  color: var(--color-text-primary);
}

.drive-file-table__empty-desc {
  font-size: var(--font-size-body);
  color: var(--color-text-secondary);
}

/* 375px：表格换成卡片，下载按钮常驻 */
@media (max-width: 767px) {
  .drive-file-table__table {
    display: none;
  }

  .drive-file-table__cards {
    display: block;
  }

  .drive-file-table__empty-icon {
    font-size: 40px;
  }
}
</style>
