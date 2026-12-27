<script setup lang="ts">
import FileIcon from '@/components/common/FileIcon.vue'
import PermissionTag from '@/components/common/PermissionTag.vue'
import { buildDownloadUrl, resolveApiPath } from '@/api/drive'
import { displayEffective, isBlocked } from '@/utils/driveTree'
import { formatBytes } from '@/utils/driveTree'
import type { DriveNodeAdmin } from '@/types/drive'
import { DRIVE_ROOT_ID as ROOT_ID } from '@/utils/driveConstants'

/**
 * 后台网盘内容表 —— 列表 / 网格视图切换（N-12）+ 下载次数（N-13）
 *
 * ⚠️ 自身标记与实际生效两列并排，不能合并。
 * ⚠️ 组件不发请求，数据由页面层下传，操作 emit 上抛。
 */

const props = withDefaults(
  defineProps<{
    items: DriveNodeAdmin[]
    selectedIds: number[]
    currentDirId: number
    /** 内容区视图模式 */
    viewMode?: 'list' | 'grid'
    /** 节点 ID → 下载次数；后端没返回时为 0 */
    downloadCounts?: Record<number, number>
    /** 搜索结果或深链高亮的节点 ID */
    highlightedId?: number | null
  }>(),
  { viewMode: 'list' },
)

const emit = defineEmits<{
  'selection-change': [ids: number[]]
  'row-click': [node: DriveNodeAdmin]
  'enter': [node: DriveNodeAdmin]
  action: [node: DriveNodeAdmin, action: 'rename' | 'move' | 'move-to-public' | 'download' | 'delete' | 'edit-md' | 'preview']
}>()

const OWN_VARIANT = {
  public: 'public',
  private: 'private',
  inherit: 'inherit',
} as const

function isRoot(node: DriveNodeAdmin): boolean {
  return node.id === ROOT_ID
}

function downloadHref(node: DriveNodeAdmin): string {
  return resolveApiPath(buildDownloadUrl(node.id))
}

function downloadCountOf(node: DriveNodeAdmin): number {
  return props.downloadCounts?.[node.id] ?? 0
}

/** 是否是可在线编辑的 Markdown 文件 */
function isMarkdown(node: DriveNodeAdmin): boolean {
  return node.kind === 'file' && node.name.toLowerCase().endsWith('.md')
}

function toggleRow(node: DriveNodeAdmin, checked: boolean): void {
  const next = checked
    ? [...props.selectedIds, node.id]
    : props.selectedIds.filter((id) => id !== node.id)
  emit('selection-change', next)
}

function toggleAll(checked: boolean): void {
  emit('selection-change', checked ? props.items.map((i) => i.id) : [])
}
</script>

<template>
  <div class="drive-admin-table">
    <!-- 列表视图 -->
    <table v-if="viewMode === 'list' && items.length > 0" class="drive-admin-table__table">
      <thead>
        <tr>
          <th scope="col" class="drive-admin-table__th drive-admin-table__th--check">
            <el-checkbox
              :model-value="selectedIds.length === items.length && items.length > 0"
              @change="toggleAll(Boolean($event))"
            />
          </th>
          <th scope="col" class="drive-admin-table__th">名称</th>
          <th scope="col" class="drive-admin-table__th drive-admin-table__th--perm">自身标记</th>
          <th scope="col" class="drive-admin-table__th drive-admin-table__th--perm">实际生效</th>
          <th scope="col" class="drive-admin-table__th drive-admin-table__th--count">下载</th>
          <th scope="col" class="drive-admin-table__th drive-admin-table__th--act">操作</th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="node in items"
          :key="node.id"
          class="drive-admin-table__row"
          :class="{ 'drive-admin-table__row--on': selectedIds.includes(node.id) || highlightedId === node.id }"
          @click="emit('row-click', node)"
          @dblclick="emit('enter', node)"
        >
          <td class="drive-admin-table__td drive-admin-table__td--check" @click.stop>
            <el-checkbox
              :model-value="selectedIds.includes(node.id)"
              @change="toggleRow(node, Boolean($event))"
            />
          </td>
          <td class="drive-admin-table__td">
            <div class="drive-admin-table__name">
              <FileIcon :kind="node.kind" :mime="node.mime" :name="node.name" />
              <span class="drive-admin-table__name-text" :title="node.name">{{ node.name }}</span>
            </div>
            <p class="drive-admin-table__path" :title="node.path">/{{ node.path }}</p>
          </td>
          <td class="drive-admin-table__td">
            <PermissionTag
              :variant="OWN_VARIANT[node.permission]"
              size="sm"
              :aria-label="`自身标记：${{ public: '公开', private: '私有', inherit: '继承' }[node.permission]}`"
            />
          </td>
          <td class="drive-admin-table__td">
            <PermissionTag
              v-if="isBlocked(node)"
              variant="blocked"
              size="sm"
              aria-label="实际生效：私有，被祖先阻断"
            />
            <PermissionTag
              v-else
              :variant="displayEffective(node)"
              size="sm"
              :aria-label="`实际生效：${displayEffective(node) === 'public' ? '公开' : '私有'}`"
            />
          </td>
          <td class="drive-admin-table__td drive-admin-table__td--count">
            {{ node.kind === 'file' ? downloadCountOf(node) : '—' }}
          </td>
          <td class="drive-admin-table__td drive-admin-table__td--act" @click.stop>
            <el-button
              v-if="node.kind === 'file'"
              link
              type="primary"
              size="small"
              @click="emit('action', node, 'preview')"
            >
              预览
            </el-button>
            <el-button
              v-if="isMarkdown(node)"
              link
              type="primary"
              size="small"
              @click="emit('action', node, 'edit-md')"
            >
              编辑
            </el-button>
            <el-button link type="primary" size="small" @click="emit('action', node, 'rename')">
              重命名
            </el-button>
            <el-button link type="primary" size="small" @click="emit('action', node, 'move')">
              移动
            </el-button>
            <el-button
              link
              type="primary"
              size="small"
              :disabled="isRoot(node)"
              @click="emit('action', node, 'move-to-public')"
            >
              移到公开目录
            </el-button>
            <a
              v-if="node.kind === 'file'"
              class="drive-admin-table__link"
              :href="downloadHref(node)"
              :download="node.name"
              target="_blank"
              rel="noopener"
              @click.stop
            >
              下载
            </a>
            <el-button
              link
              type="danger"
              size="small"
              :disabled="isRoot(node)"
              @click="emit('action', node, 'delete')"
            >
              删除
            </el-button>
          </td>
        </tr>
      </tbody>
    </table>

    <!-- 网格视图（N-12） -->
    <div v-else-if="viewMode === 'grid' && items.length > 0" class="drive-admin-table__grid">
      <article
        v-for="node in items"
        :key="node.id"
        class="drive-admin-table__tile"
        :class="{ 'drive-admin-table__tile--on': selectedIds.includes(node.id) || highlightedId === node.id }"
        @click="emit('row-click', node)"
        @dblclick="emit('enter', node)"
      >
        <div class="drive-admin-table__tile-head">
          <el-checkbox
            :model-value="selectedIds.includes(node.id)"
            @click.stop
            @change="toggleRow(node, Boolean($event))"
          />
          <FileIcon :kind="node.kind" :mime="node.mime" :name="node.name" />
        </div>
        <p class="drive-admin-table__tile-name" :title="node.name">{{ node.name }}</p>
        <p class="drive-admin-table__path" :title="node.path">/{{ node.path }}</p>
        <div class="drive-admin-table__tile-tags">
          <PermissionTag
            :variant="isBlocked(node) ? 'blocked' : displayEffective(node)"
            size="sm"
          />
          <span v-if="node.kind === 'file'" class="drive-admin-table__tile-meta">
            {{ formatBytes(node.size) }} · {{ downloadCountOf(node) }} 次下载
          </span>
        </div>
        <div class="drive-admin-table__tile-actions" @click.stop>
          <el-button
            v-if="node.kind === 'file'"
            link
            type="primary"
            size="small"
            @click="emit('action', node, 'preview')"
          >
            预览
          </el-button>
          <el-button
            v-if="isMarkdown(node)"
            link
            type="primary"
            size="small"
            @click="emit('action', node, 'edit-md')"
          >
            编辑
          </el-button>
          <el-button link type="primary" size="small" @click="emit('action', node, 'rename')">
            重命名
          </el-button>
          <el-button link type="primary" size="small" @click="emit('action', node, 'move')">
            移动
          </el-button>
          <el-button
            link
            type="danger"
            size="small"
            :disabled="isRoot(node)"
            @click="emit('action', node, 'delete')"
          >
            删除
          </el-button>
        </div>
      </article>
    </div>

    <!-- 移动端卡片列表 -->
    <ul v-if="items.length > 0" class="drive-admin-table__cards">
      <li
        v-for="node in items"
        :key="node.id"
        class="drive-admin-table__card"
        :class="{ 'drive-admin-table__card--on': selectedIds.includes(node.id) }"
        @click="emit('row-click', node)"
      >
        <div class="drive-admin-table__card-head">
          <el-checkbox
            :model-value="selectedIds.includes(node.id)"
            @click.stop
            @change="toggleRow(node, Boolean($event))"
          />
          <FileIcon :kind="node.kind" :mime="node.mime" :name="node.name" />
          <span class="drive-admin-table__name-text" :title="node.name">{{ node.name }}</span>
        </div>
        <p class="drive-admin-table__path">/{{ node.path }}</p>
        <div class="drive-admin-table__card-perms">
          <PermissionTag
            :variant="OWN_VARIANT[node.permission]"
            size="sm"
          />
          <PermissionTag
            :variant="isBlocked(node) ? 'blocked' : displayEffective(node)"
            size="sm"
          />
        </div>
        <p v-if="node.kind === 'file'" class="drive-admin-table__tile-meta">
          {{ formatBytes(node.size) }} · {{ downloadCountOf(node) }} 次下载
        </p>
        <div class="drive-admin-table__card-actions" @click.stop>
          <el-button
            v-if="node.kind === 'file'"
            link
            type="primary"
            size="small"
            @click="emit('action', node, 'preview')"
          >
            预览
          </el-button>
          <el-button
            v-if="isMarkdown(node)"
            link
            type="primary"
            size="small"
            @click="emit('action', node, 'edit-md')"
          >
            编辑
          </el-button>
          <el-button link type="primary" size="small" @click="emit('action', node, 'rename')">
            重命名
          </el-button>
          <el-button link type="primary" size="small" @click="emit('action', node, 'move')">
            移动
          </el-button>
          <el-button
            link
            type="primary"
            size="small"
            :disabled="isRoot(node)"
            @click="emit('action', node, 'move-to-public')"
          >
            移到公开目录
          </el-button>
          <el-button
            link
            type="danger"
            size="small"
            :disabled="isRoot(node)"
            @click="emit('action', node, 'delete')"
          >
            删除
          </el-button>
        </div>
      </li>
    </ul>

    <div v-if="items.length === 0" class="drive-admin-table__empty">
      <el-icon class="drive-admin-table__empty-icon"><Folder /></el-icon>
      <p class="drive-admin-table__empty-title">这个目录还是空的</p>
      <p class="drive-admin-table__empty-desc">上传文件或新建文件夹来添加内容。</p>
    </div>
  </div>
</template>

<style scoped>
.drive-admin-table {
  width: 100%;
}

.drive-admin-table__table {
  width: 100%;
  border-collapse: collapse;
}

.drive-admin-table__th {
  height: 32px;
  padding: 0 var(--space-3);
  background-color: var(--color-bg-subtle);
  border-bottom: 1px solid var(--color-border-light);
  font-size: var(--font-size-caption);
  font-weight: 500;
  color: var(--color-text-regular);
  text-align: left;
}

.drive-admin-table__th--check {
  width: 40px;
}

.drive-admin-table__th--perm {
  width: 90px;
}

.drive-admin-table__th--count {
  width: 56px;
}

.drive-admin-table__th--act {
  width: 360px;
  text-align: right;
}

.drive-admin-table__td {
  height: 34px;
  padding: 4px var(--space-3);
  border-bottom: 1px solid var(--color-border-lighter);
  font-size: var(--font-size-body);
  color: var(--color-text-regular);
}

.drive-admin-table__td--count {
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
  font-variant-numeric: tabular-nums;
}

.drive-admin-table__td--act {
  text-align: right;
  white-space: nowrap;
}

.drive-admin-table__row {
  cursor: pointer;
}

.drive-admin-table__row:hover .drive-admin-table__td {
  background-color: var(--color-bg-surface);
}

.drive-admin-table__row--on .drive-admin-table__td {
  background-color: var(--color-primary-light-9);
}

.drive-admin-table__name {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.drive-admin-table__name-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--color-text-primary);
}

.drive-admin-table__path {
  margin-top: 2px;
  font-size: var(--font-size-micro);
  color: var(--color-text-placeholder);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.drive-admin-table__link {
  margin: 0 var(--space-2);
  font-size: var(--font-size-small, 13px);
  color: var(--color-primary);
}

/* 网格视图 */
.drive-admin-table__grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(210px, 1fr));
  gap: var(--space-3);
}

.drive-admin-table__tile {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-3);
  border: 1px solid var(--color-border-lighter);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
  cursor: pointer;
  min-width: 0;
}

.drive-admin-table__tile--on {
  border-color: var(--color-primary);
  background-color: var(--color-primary-light-9);
}

.drive-admin-table__tile-head {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.drive-admin-table__tile-name {
  margin: 0;
  font-size: var(--font-size-body);
  color: var(--color-text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.drive-admin-table__tile-tags {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-wrap: wrap;
}

.drive-admin-table__tile-meta {
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
  font-variant-numeric: tabular-nums;
}

.drive-admin-table__tile-actions {
  display: flex;
  gap: var(--space-1);
  flex-wrap: wrap;
}

/* 移动端卡片 */
.drive-admin-table__cards {
  display: none;
}

.drive-admin-table__card {
  padding: var(--space-3);
  margin-bottom: var(--space-3);
  border: 1px solid var(--color-border-light);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
}

.drive-admin-table__card--on {
  border-color: var(--color-primary);
}

.drive-admin-table__card-head {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.drive-admin-table__card-perms {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: var(--space-1);
  margin-top: var(--space-2);
}

.drive-admin-table__card-actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-1);
  margin-top: var(--space-2);
}

.drive-admin-table__empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-8) var(--space-4);
  text-align: center;
}

.drive-admin-table__empty-icon {
  font-size: 40px;
  color: var(--color-text-placeholder);
}

.drive-admin-table__empty-title {
  font-size: var(--font-size-body-lg);
  font-weight: 600;
  color: var(--color-text-primary);
}

.drive-admin-table__empty-desc {
  font-size: var(--font-size-body);
  color: var(--color-text-secondary);
}

@media (max-width: 767px) {
  .drive-admin-table__table,
  .drive-admin-table__grid {
    display: none;
  }

  .drive-admin-table__cards {
    display: block;
  }
}
</style>
