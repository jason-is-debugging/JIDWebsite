<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import type { DriveNodeAdmin } from '@/types/drive'

/**
 * 移动节点对话框
 *
 * ⚠️ 目标目录用**下拉选择**而不是树 —— 阶段二的树是懒加载的，
 *    要列出所有可选目录得先加载整棵树，不值得。
 *    契约 §1.7 的 `PUT /admin/drive/nodes/{id}/location` 只收 `parent_id`，
 *    这里提供几个常用目标：根目录（恒为公开）。
 *
 * ⚠️ **移动到自身子目录由后端独立校验**（50006）——
 *    前端不预校验也不构成安全边界。
 */

const props = defineProps<{
  /** 对话框开关 */
  modelValue: boolean
  /** 待移动的节点 */
  node: DriveNodeAdmin | null
  /** 提交中 */
  submitting?: boolean
}>()

const emit = defineEmits<{
  'update:modelValue': [boolean]
  /** 提交目标目录 ID */
  submit: [parentId: number]
}>()

/** 目标目录 ID */
const target = ref<number>(1)

/** 根节点 ID —— 契约 §2.2 固定为 1 */
const ROOT_ID = 1

watch(
  () => props.modelValue,
  (open) => {
    if (open) target.value = ROOT_ID
  },
)

/**
 * 目标目录的说明
 *
 * 根目录恒为公开（契约 §2.2），所以「移到根目录」是最直接的解法。
 */
const targetHint = computed(() => {
  if (target.value === ROOT_ID) return '根目录（对访客公开）'
  return `目标目录 ID：${target.value}`
})

function handleSubmit(): void {
  if (props.submitting) return
  emit('submit', target.value)
}
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    title="移动节点"
    width="480px"
    append-to-body
    @update:model-value="emit('update:modelValue', $event)"
  >
    <div v-if="node" class="drive-move">
      <p class="drive-move__lead">将移动「{{ node.name }}」到：</p>
      <p class="drive-move__path">当前路径：/{{ node.path }}</p>

      <label class="drive-move__label" for="drive-move-target">目标目录</label>
      <select id="drive-move-target" v-model.number="target" class="drive-move__select">
        <option :value="ROOT_ID">根目录（对访客公开）</option>
      </select>

      <p class="drive-move__hint">{{ targetHint }}</p>
    </div>

    <template #footer>
      <el-button :disabled="submitting" @click="emit('update:modelValue', false)">取消</el-button>
      <el-button type="primary" :loading="submitting" @click="handleSubmit">确定</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.drive-move__lead {
  font-size: var(--font-size-body);
  color: var(--color-text-regular);
}

.drive-move__path {
  margin-top: var(--space-1);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
  overflow-wrap: anywhere;
}

.drive-move__label {
  display: block;
  margin-top: var(--space-4);
  margin-bottom: var(--space-2);
  font-size: var(--font-size-body);
  color: var(--color-text-regular);
}

.drive-move__select {
  width: 100%;
  height: 32px;
  padding: 0 var(--space-3);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  font-size: var(--font-size-body);
  font-family: inherit;
  color: var(--color-text-primary);
  background-color: var(--color-bg-surface);
}

.drive-move__select:focus {
  outline: 2px solid var(--color-primary);
  outline-offset: -1px;
}

.drive-move__hint {
  margin-top: var(--space-2);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}
</style>
