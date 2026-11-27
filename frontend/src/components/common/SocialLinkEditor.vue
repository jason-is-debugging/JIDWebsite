<script setup lang="ts">
import { computed } from 'vue'
import { ElMessageBox } from 'element-plus'
import SocialLinkRow from '@/components/common/SocialLinkRow.vue'
import type { SocialLink } from '@/types/siteConfig'
import { useMediaQuery } from '@/composables/useMediaQuery'

/**
 * 社交链接编辑器
 *
 * 契约的元素结构没有 id（只有 name/kind/url/icon/enabled/sort_order），
 * 所以编辑列表里生成临时 id 作为 Vue key，提交前把 sort_order 归一化为 1..n 连续值
 */

const props = defineProps<{
  /** 社交链接列表（v-model） */
  modelValue: SocialLink[]
}>()

const emit = defineEmits<{
  'update:modelValue': [value: SocialLink[]]
}>()

/** 契约 §3.5.3：最多 20 项 */
const MAX_LINKS = 20

/** 移动端改用卡片列表，桌面端用紧凑网格 */
const isMobile = useMediaQuery('(max-width: 767px)')

/** 带临时 id 的编辑行 */
interface EditableLink extends SocialLink {
  /** 前端临时 id，仅用于 Vue key 与列表操作定位 */
  localId: number
}

let localIdSeed = 0

const rows = computed<EditableLink[]>(() =>
  props.modelValue.map((link) => ({ ...link, localId: localIdSeed++ })),
)

/** 把编辑行同步回父组件，提交前归一化 sort_order */
function sync(next: EditableLink[]): void {
  const normalized = next.map((link, index) => ({
    name: link.name,
    kind: link.kind,
    url: link.url,
    icon: link.icon,
    enabled: link.enabled,
    sort_order: index + 1,
  }))
  emit('update:modelValue', normalized)
}

/** 新增一条空链接 */
function addLink(): void {
  if (rows.value.length >= MAX_LINKS) {
    void ElMessageBox.alert(`社交链接最多 ${MAX_LINKS} 项`, '已达上限', {
      confirmButtonText: '知道了',
    })
    return
  }
  sync([
    ...rows.value.map((r) => ({ ...r })),
    {
      name: '',
      kind: 'custom',
      url: '',
      icon: null,
      enabled: true,
      sort_order: rows.value.length + 1,
      localId: localIdSeed++,
    },
  ])
}

/** 更新某一项的字段 */
function updateField(index: number, patch: Partial<SocialLink>): void {
  const next = rows.value.map((row, i) => (i === index ? { ...row, ...patch } : { ...row }))
  sync(next)
}

/** 删除一项 —— 危险操作，二次确认 */
async function removeLink(index: number): Promise<void> {
  const link = rows.value[index]
  if (!link) return
  try {
    await ElMessageBox.confirm(
      `确定要删除「${link.name || '未命名链接'}」吗？删除后需要重新配置才能恢复。`,
      '删除社交链接',
      { type: 'warning', confirmButtonText: '删除', cancelButtonText: '取消' },
    )
  } catch {
    return
  }
  sync(rows.value.filter((_, i) => i !== index).map((r) => ({ ...r })))
}

/** 上移一位 */
function moveUp(index: number): void {
  if (index === 0) return
  const next = rows.value.map((r) => ({ ...r }))
  const tmp = next[index - 1]
  next[index - 1] = next[index]
  next[index] = tmp
  sync(next)
}

/** 下移一位 */
function moveDown(index: number): void {
  if (index === rows.value.length - 1) return
  const next = rows.value.map((r) => ({ ...r }))
  const tmp = next[index + 1]
  next[index + 1] = next[index]
  next[index] = tmp
  sync(next)
}
</script>

<template>
  <div class="social-link-editor">
    <div v-if="rows.length === 0" class="social-link-editor__empty">
      <p class="social-link-editor__empty-text">还没有社交链接</p>
      <el-button type="primary" plain size="small" @click="addLink">添加链接</el-button>
    </div>

    <!-- 编辑列表：桌面端紧凑网格，移动端竖向卡片 -->
    <div
      v-else
      class="social-link-editor__list"
      :class="{ 'social-link-editor__list--mobile': isMobile }"
    >
      <SocialLinkRow
        v-for="(row, index) in rows"
        :key="row.localId"
        :link="row"
        :index="index"
        :total="rows.length"
        @patch="(patch: Partial<SocialLink>) => updateField(index, patch)"
        @move-up="moveUp(index)"
        @move-down="moveDown(index)"
        @remove="removeLink(index)"
      />
    </div>

    <div v-if="rows.length > 0" class="social-link-editor__footer">
      <el-button
        type="primary"
        plain
        size="small"
        :disabled="rows.length >= MAX_LINKS"
        @click="addLink"
      >
        添加链接
      </el-button>
      <span class="social-link-editor__count">{{ rows.length }} / {{ MAX_LINKS }}</span>
    </div>
  </div>
</template>

<style scoped>
.social-link-editor__empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-6) 0;
}

.social-link-editor__empty-text {
  font-size: var(--font-size-body);
  color: var(--color-text-secondary);
}

.social-link-editor__list {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

/* 移动端每行独立成卡片 */
.social-link-editor__list--mobile {
  gap: var(--space-3);
}

.social-link-editor__list--mobile > * {
  padding: var(--space-4);
  border: 1px solid var(--color-border-light);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
}

.social-link-editor__footer {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  margin-top: var(--space-3);
}

.social-link-editor__count {
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}
</style>
