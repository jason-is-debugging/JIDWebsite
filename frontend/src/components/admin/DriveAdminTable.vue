<script setup lang="ts">
import { computed } from 'vue'
import FileIcon from '@/components/common/FileIcon.vue'
import PermissionTag from '@/components/common/PermissionTag.vue'
import { buildDownloadUrl, resolveApiPath } from '@/api/drive'
import { displayEffective, isBlocked } from '@/utils/driveTree'
import type { DriveNodeAdmin } from '@/types/drive'
import { DRIVE_ROOT_ID as ROOT_ID } from '@/utils/driveConstants'

/**
 * 后台网盘内容表
 *
 * ⚠️ **不与访客的 DriveFileTable 合并** —— 列定义、选择行为、空态文案、
 *    操作列全不同，合并会产生一堆 `isAdmin` 分支 props。
 *
 * ⚠️ **「自身标记」与「实际生效」是两列**（UI 设计 §3.2）。
 *    两者必须并排对比着看 —— 组合 5（自身公开但被阻断）就是靠这个对比
 *    才看得出来，只显示一枚标签的话管理员会以为设置生效了。
 *
 * ⚠️ 组件**不发请求** —— 数据由页面层下传，操作由 emit 上抛。
 */

const props = defineProps<{
  /** 当前目录的内容条目 */
  items: DriveNodeAdmin[]
  /** 已选中的节点 ID */
  selectedIds: number[]
  /** 当前列表所在目录的 ID —— 根节点不可改名 / 删除 */
  currentDirId: number
}>()

const emit = defineEmits<{
  /** 选中项变化 */
  'selection-change': [ids: number[]]
  /** 单击某行 —— 选中该节点（权限面板的目标） */
  'row-click': [node: DriveNodeAdmin]
  /** 双击某行 —— 目录进入 */
  'enter': [node: DriveNodeAdmin]
  /** 行内操作 */
  action: [node: DriveNodeAdmin, action: 'rename' | 'move' | 'move-to-public' | 'download' | 'delete']
}>()

/** 根节点 ID —— 契约 §2.2 固定为 1 */

/** 该节点是否是受保护的根节点 */
function isRoot(node: DriveNodeAdmin): boolean {
  return node.id === ROOT_ID
}

/**
 * 自身标记的展示变体
 *
 * `permission` 是管理员自己设的值 —— 三种可能。
 */
const ownVariant = computed(() => {
  const map = { public: 'public', private: 'private', inherit: 'inherit' } as const
  return map
})

/** 下载地址 —— 走原生 `<a>`，不占内存 */
function downloadHref(node: DriveNodeAdmin): string {
  return resolveApiPath(buildDownloadUrl(node.id))
}

/** 切换某行的选中状态 */
function toggleRow(node: DriveNodeAdmin, checked: boolean): void {
  const next = checked
    ? [...props.selectedIds, node.id]
    : props.selectedIds.filter((id) => id !== node.id)
  emit('selection-change', next)
}

/** 全选 / 全不选 */
function toggleAll(checked: boolean): void {
  emit('selection-change', checked ? props.items.map((i) => i.id) : [])
}
</script>

<template>
  <div class="drive-admin-table">
    <!-- 桌面：表格 -->
    <table v-if="items.length > 0" class="drive-admin-table__table">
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
          <th scope="col" class="drive-admin-table__th drive-admin-table__th--act">操作</th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="node in items"
          :key="node.id"
          class="drive-admin-table__row"
          :class="{ 'drive-admin-table__row--on': selectedIds.includes(node.id) }"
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
            <!-- 完整路径 —— 管理员一眼定位文件，不必展开树 -->
            <p class="drive-admin-table__path" :title="node.path">/{{ node.path }}</p>
          </td>

          <td class="drive-admin-table__td">
            <PermissionTag
              :variant="ownVariant[node.permission]"
              size="sm"
              :aria-label="`自身标记：${{ public: '公开', private: '私有', inherit: '继承' }[node.permission]}`"
            />
          </td>

          <td class="drive-admin-table__td">
            <!-- 被阻断 → 用阻断紫，与「自己设的私有」视觉上区分开 -->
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

          <td class="drive-admin-table__td drive-admin-table__td--act" @click.stop>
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

    <!-- 移动端：卡片列表，权限标记竖排 -->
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

        <!-- 竖排 —— 横排两枚标记在 375px 下必然溢出 -->
        <div class="drive-admin-table__card-perms">
          <PermissionTag
            :variant="ownVariant[node.permission]"
            size="sm"
            :aria-label="`自身标记：${{ public: '公开', private: '私有', inherit: '继承' }[node.permission]}`"
          />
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
        </div>

        <div class="drive-admin-table__card-actions" @click.stop>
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

    <!-- 空态 —— 后台空目录是「待办」，不是终局 -->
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

.drive-admin-table__th--act {
  /* 5 个操作（重命名 / 移动 / 移到公开目录 / 下载 / 删除） */
  width: 280px;
  text-align: right;
}

.drive-admin-table__td {
  /* 后台紧凑密度 —— 行高 34px */
  height: 34px;
  padding: 4px var(--space-3);
  border-bottom: 1px solid var(--color-border-lighter);
  font-size: var(--font-size-body);
  color: var(--color-text-regular);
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
  .drive-admin-table__table {
    display: none;
  }

  .drive-admin-table__cards {
    display: block;
  }
}
</style>
