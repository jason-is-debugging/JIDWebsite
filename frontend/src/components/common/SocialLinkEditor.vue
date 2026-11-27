<script setup lang="ts">
import { computed } from 'vue'
import { ElMessageBox } from 'element-plus'
import SocialLinkRow from '@/components/common/SocialLinkRow.vue'
import type { SocialLink } from '@/types/siteConfig'
import { useMediaQuery } from '@/composables/useMediaQuery'

/**
 * 社交链接编辑器
 *
 * 契约 §2.3：社交链接带服务端生成的 `id`（`sl_` + 16 位十六进制）。
 * 编辑时**必须保留 id**，提交时一并回传 —— 否则服务端视为新条目、重新分配 id，
 * 用户的编辑意图会丢失（契约 §2.3.1）。
 *
 * 排序语义与身份语义是两回事：id 保持不变，sortOrder 提交前归一化为 1..n。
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

/**
 * 本地临时 id 的种子
 *
 * 只给「本地新增、还没保存过」的条目用。
 * 已有条目直接用契约的 `id` 当 Vue key —— 不另造 id（审计 G-1）。
 *
 * ⚠️ 种子**不能**在 computed 里自增：computed 重算时 key 会全变，
 *    导致 SocialLinkRow 整体卸载重建，用户正在输入的内容会丢失
 */
let localIdSeed = 0

/** 编辑行的 key */
function keyOf(link: SocialLink, index: number): string {
  if (link.id) return link.id
  // 本地新增的条目没有 id，用索引 + 固定前缀占位
  return `local-${index}-${link.name}`
}

/** 把编辑行同步回父组件 —— 保留 id，排序归一化为 1..n */
function sync(next: SocialLink[]): void {
  const normalized = next.map((link, index) => ({
    // 已有 id 必须回传；本地新增的条目不带 id（服务端会分配）
    ...(link.id ? { id: link.id } : {}),
    name: link.name,
    kind: link.kind,
    url: link.url,
    icon: link.icon,
    enabled: link.enabled,
    sortOrder: index + 1,
  }))
  emit('update:modelValue', normalized)
}

/** 新增一条空链接 */
function addLink(): void {
  if (props.modelValue.length >= MAX_LINKS) {
    void ElMessageBox.alert(`社交链接最多 ${MAX_LINKS} 项`, '已达上限', {
      confirmButtonText: '知道了',
    })
    return
  }
  localIdSeed += 1
  sync([
    ...props.modelValue.map((r) => ({ ...r })),
    {
      name: '',
      kind: 'custom',
      url: '',
      icon: null,
      enabled: true,
      sortOrder: props.modelValue.length + 1,
    },
  ])
}

/** 更新某一项的字段 */
function updateField(index: number, patch: Partial<SocialLink>): void {
  const next = props.modelValue.map((row, i) => (i === index ? { ...row, ...patch } : { ...row }))
  sync(next)
}

/** 删除一项 —— 危险操作，二次确认 */
async function removeLink(index: number): Promise<void> {
  const link = props.modelValue[index]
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
  sync(props.modelValue.filter((_, i) => i !== index).map((r) => ({ ...r })))
}

/** 上移一位 */
function moveUp(index: number): void {
  if (index === 0) return
  const next = props.modelValue.map((r) => ({ ...r }))
  const tmp = next[index - 1]
  next[index - 1] = next[index]
  next[index] = tmp
  sync(next)
}

/** 下移一位 */
function moveDown(index: number): void {
  if (index === props.modelValue.length - 1) return
  const next = props.modelValue.map((r) => ({ ...r }))
  const tmp = next[index + 1]
  next[index + 1] = next[index]
  next[index] = tmp
  sync(next)
}

/** 行数 —— 模板里多处要用 */
const count = computed(() => props.modelValue.length)
</script>

<template>
  <div class="social-link-editor">
    <div v-if="count === 0" class="social-link-editor__empty">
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
        v-for="(row, index) in props.modelValue"
        :key="keyOf(row, index)"
        :link="row"
        :index="index"
        :total="count"
        @patch="(patch: Partial<SocialLink>) => updateField(index, patch)"
        @move-up="moveUp(index)"
        @move-down="moveDown(index)"
        @remove="removeLink(index)"
      />
    </div>

    <div v-if="count > 0" class="social-link-editor__footer">
      <el-button
        type="primary"
        plain
        size="small"
        :disabled="count >= MAX_LINKS"
        @click="addLink"
      >
        添加链接
      </el-button>
      <span class="social-link-editor__count">{{ count }} / {{ MAX_LINKS }}</span>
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
