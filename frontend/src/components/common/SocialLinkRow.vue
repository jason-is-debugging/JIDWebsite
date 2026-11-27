<script setup lang="ts">
import { computed } from 'vue'
import type { SocialLink } from '@/types/siteConfig'
import type { SocialLinkKind } from '@/types/enums'
import { SOCIAL_LINK_KIND_ICONS, SOCIAL_LINK_KIND_LABELS } from '@/types/enums'

/**
 * 单条社交链接的编辑行
 *
 * 抽成独立组件有两个原因：
 *   1. el-table 的 slot 作用域类型在 vue-tsc 下不好表达，独立组件更干净
 *   2. 桌面表格行与移动端卡片共用同一份编辑逻辑，不重复写
 */

const props = withDefaults(
  defineProps<{
    /** 该行的数据 */
    link: SocialLink
    /** 在列表中的位置，用于排序按钮的启用判断 */
    index: number
    /** 总条数 */
    total: number
  }>(),
  {
    index: 0,
    total: 1,
  },
)

const emit = defineEmits<{
  /** 字段变更 */
  patch: [patch: Partial<SocialLink>]
  /** 上移 */
  moveUp: []
  /** 下移 */
  moveDown: []
  /** 删除 */
  remove: []
}>()

const kinds = Object.keys(SOCIAL_LINK_KIND_LABELS) as SocialLinkKind[]

/** 类型变化时同步默认图标 */
function onKindChange(kind: SocialLinkKind): void {
  emit('patch', { kind, icon: SOCIAL_LINK_KIND_ICONS[kind] })
}

/** 是否可上移 */
const canMoveUp = computed(() => props.index > 0)
/** 是否可下移 */
const canMoveDown = computed(() => props.index < props.total - 1)
</script>

<template>
  <div class="social-link-row">
    <el-input
      :model-value="link.name"
      placeholder="GitHub"
      maxlength="32"
      @update:model-value="(v: string) => emit('patch', { name: v })"
    />

    <el-select
      :model-value="link.kind"
      @update:model-value="(v: SocialLinkKind) => onKindChange(v)"
    >
      <el-option
        v-for="kind in kinds"
        :key="kind"
        :label="SOCIAL_LINK_KIND_LABELS[kind]"
        :value="kind"
      />
    </el-select>

    <el-input
      :model-value="link.url"
      placeholder="https://github.com/yourname"
      maxlength="512"
      @update:model-value="(v: string) => emit('patch', { url: v })"
    />

    <el-switch
      :model-value="link.enabled"
      @update:model-value="(v: boolean) => emit('patch', { enabled: v })"
    />

    <div class="social-link-row__sort">
      <el-button
        text
        size="small"
        :disabled="!canMoveUp"
        aria-label="上移"
        @click="emit('moveUp')"
      >
        <el-icon><ArrowUp /></el-icon>
      </el-button>
      <el-button
        text
        size="small"
        :disabled="!canMoveDown"
        aria-label="下移"
        @click="emit('moveDown')"
      >
        <el-icon><ArrowDown /></el-icon>
      </el-button>
    </div>

    <el-button text size="small" type="danger" @click="emit('remove')">
      删除
    </el-button>
  </div>
</template>

<style scoped>
.social-link-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 130px minmax(0, 1.6fr) 70px 80px 70px;
  gap: var(--space-2);
  align-items: center;
}

.social-link-row__sort {
  display: flex;
  gap: var(--space-1);
  justify-content: center;
}

@media (max-width: 767px) {
  .social-link-row {
    grid-template-columns: 1fr;
    gap: var(--space-3);
  }
}
</style>
