<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import PermissionTag from '@/components/common/PermissionTag.vue'
import { useDialogWidth } from '@/composables/useDialogWidth'
import { displayEffective, PERMISSION_OPTION_HINTS } from '@/utils/driveTree'
import type { Permission } from '@/types/enums'
import type { DriveNodeAdmin } from '@/types/drive'

/**
 * 批量设置权限对话框
 *
 * ⚠️ **必须列出每个选中节点的「自身 / 实际」对照** ——
 *    否则管理员不知道自己在批量改什么。
 *
 * ⚠️ **不预告「设置后的实际生效值」** —— 各节点的祖先链不同，
 *    要算准需要 N 次后端计算，后端也未必能一次算准（UI §十.4）。
 *    只说明意图与影响。
 */

const props = defineProps<{
  /** 对话框开关 */
  modelValue: boolean
  /** 选中的节点 */
  nodes: DriveNodeAdmin[]
}>()

const emit = defineEmits<{
  'update:modelValue': [boolean]
  submit: [permission: Permission]
}>()

/** 三选一的选中值 */
const choice = ref<Permission>('inherit')

/** 对话框打开时重置 */
watch(
  () => props.modelValue,
  (open) => {
    if (open) choice.value = 'inherit'
  },
)

/** 选项说明 */
const hint = computed(() => PERMISSION_OPTION_HINTS[choice.value])

/** 设为 private 时的额外警告 —— 影响的是子内容 */
const privateWarning = computed(() =>
  choice.value === 'private'
    ? `设为「私有」会让这 ${props.nodes.length} 个节点及其子内容对访客隐藏。`
    : '',
)

/** 自身标记的展示变体 */
const OWN_VARIANT = {
  public: 'public',
  private: 'private',
  inherit: 'inherit',
} as const

/** 实际生效的展示变体 */
function effectiveVariant(node: DriveNodeAdmin): 'public' | 'private' {
  return displayEffective(node)
}

/** 弹窗宽度 —— 移动端全屏（UI §6.2） */
const dialogWidth = useDialogWidth('560px')
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    title="批量设置权限"
    :width="dialogWidth"
    append-to-body
    @update:model-value="emit('update:modelValue', $event)"
  >
    <p class="drive-batch__lead">将对 {{ nodes.length }} 个选中节点统一设置权限：</p>

    <!-- 每个节点的「自身 / 实际」对照 -->
    <ul class="drive-batch__list">
      <li v-for="node in nodes" :key="node.id" class="drive-batch__item">
        <span class="drive-batch__name" :title="node.name">{{ node.name }}</span>
        <span class="drive-batch__tags">
          <PermissionTag
            :variant="OWN_VARIANT[node.permission]"
            size="sm"
            :aria-label="`自身标记：${{ public: '公开', private: '私有', inherit: '继承' }[node.permission]}`"
          />
          <PermissionTag
            :variant="effectiveVariant(node)"
            size="sm"
            :aria-label="`实际生效：${effectiveVariant(node) === 'public' ? '公开' : '私有'}`"
          />
        </span>
      </li>
    </ul>

    <!-- 三选一 -->
    <div class="drive-batch__segment" role="radiogroup" aria-label="批量权限">
      <button
        v-for="option in (['public', 'private', 'inherit'] as const)"
        :key="option"
        type="button"
        class="drive-batch__option"
        :class="{ 'drive-batch__option--on': choice === option }"
        role="radio"
        :aria-checked="choice === option"
        @click="choice = option"
      >
        <PermissionTag
          :variant="option"
          size="sm"
          :aria-label="`权限选项：${{ public: '公开', private: '私有', inherit: '继承' }[option]}`"
        />
      </button>
    </div>

    <p class="drive-batch__hint">{{ hint }}</p>
    <p v-if="privateWarning" class="drive-batch__warning">{{ privateWarning }}</p>

    <template #footer>
      <el-button @click="emit('update:modelValue', false)">取消</el-button>
      <el-button type="primary" @click="emit('submit', choice)">确认</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.drive-batch__lead {
  font-size: var(--font-size-body);
  color: var(--color-text-regular);
}

.drive-batch__list {
  max-height: 200px;
  overflow-y: auto;
  margin: var(--space-3) 0;
  padding: var(--space-2);
  border: 1px solid var(--color-border-lighter);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-subtle);
}

.drive-batch__item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  padding: var(--space-1) 0;
}

.drive-batch__name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: var(--font-size-caption);
  color: var(--color-text-primary);
}

.drive-batch__tags {
  display: flex;
  flex-shrink: 0;
  gap: var(--space-1);
}

.drive-batch__segment {
  display: flex;
  gap: var(--space-1);
}

.drive-batch__option {
  flex: 1;
  padding: 4px 0;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-sm);
  background-color: var(--color-bg-surface);
  cursor: pointer;
}

.drive-batch__option--on {
  border-color: var(--color-primary);
  background-color: var(--color-primary-light-9);
}

.drive-batch__hint {
  margin-top: var(--space-2);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.drive-batch__warning {
  margin-top: var(--space-2);
  padding: var(--space-2) var(--space-3);
  border-left: 3px solid var(--color-warning);
  border-radius: var(--radius-sm);
  background-color: var(--color-warning-light-9);
  font-size: var(--font-size-caption);
  color: var(--color-text-primary);
}
</style>
