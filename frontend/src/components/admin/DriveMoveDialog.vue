<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { getAdminTree } from '@/api/driveAdmin'
import { useDialogWidth } from '@/composables/useDialogWidth'
import { DRIVE_ROOT_ID, DRIVE_ROOT_NAME } from '@/utils/driveConstants'
import type { DriveNodeAdmin } from '@/types/drive'

/**
 * 通用移动节点对话框
 *
 * ⚠️ **与「移到公开目录」是两个动作**（UI 设计 §3.3.2 组合 5 的出路按钮）：
 *    - 本对话框 = **通用移动**，管理员自己挑目标目录
 *    - 「移到公开目录」 = 一步到位把节点挪到根目录，**不开对话框**
 *    以前两者共用一个对话框，且目标下拉里只有「根目录」一项 ——
 *    于是「移动」这个能力实际不可用。
 *
 * ## 目标目录选择器怎么实现
 *
 * 用 `el-tree-select` + **懒加载**：
 * - 目录树是懒加载的（契约 §1.1），要列出所有可选目录得先加载整棵树
 * - `el-tree-select` 把 `lazy` / `load` 透传给内层 `ElTree`，
 *   展开哪层才请求哪层 —— 与左侧目录树（`DriveTree.vue`）同一套加载语义
 *
 * ⚠️ **根目录是树里的第一个节点** —— 不把它放进树里，
 *    `el-tree-select` 找不到它的 label，输入框里就显示裸的 `1`。
 *
 * ⚠️ **`resolve` 必须被无条件调用** —— 成功 / 失败 / 空数组三种情况都要调，
 *    否则那个节点会永远转圈。
 *
 * ⚠️ **只列目录，不列文件** —— 契约 §1.7 要求目标是**目录**，
 *    文件做目标会被后端以 50004 拒绝。
 *
 * ⚠️ **移动到自身子目录由后端独立校验**（50006）——
 *    前端不预校验也不构成安全边界。
 */

/** el-tree-select 的节点键 —— 必须用稳定唯一 ID，不能用文件名或路径 */
const NODE_KEY = 'id'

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
const target = ref<number>(DRIVE_ROOT_ID)

/** 树数据加载失败 —— 显示提示 */
const loadError = ref(false)

/**
 * 树的初始数据 —— **只有根目录一个节点**，且必须是**稳定的同一个引用**
 *
 * ⚠️ 同 `DriveTree.vue`：模板里的字面量 `[]` 每次重渲染都是新数组，
 *    会触发 el-tree 的 `setData` 把刚加载出来的懒加载子节点清掉。
 *
 * ⚠️ 根目录自己**不查接口** —— 它就是根，内容就是 `getAdminTree(1)` 的结果。
 */
const TREE_DATA: Record<string, unknown>[] = [
  { id: DRIVE_ROOT_ID, label: DRIVE_ROOT_NAME, isLeaf: false },
]

/** 弹窗宽度 —— 移动端全屏（UI §6.2） */
const dialogWidth = useDialogWidth('480px')

/**
 * 打开时重置目标为根目录
 *
 * ⚠️ 重置成根目录而不是空 —— 根目录是唯一**必然合法**的目标
 *    （永远存在、永远是目录、永远不是任何节点的子孙），
 *    管理员直接点确定就有意义。
 */
watch(
  () => props.modelValue,
  (open) => {
    if (open) {
      target.value = DRIVE_ROOT_ID
      loadError.value = false
    }
  },
)

/** el-tree-select 的 props 映射 —— `isLeaf` 用后端真实口径 */
const treeProps = {
  label: 'label',
  children: 'children',
  isLeaf: 'isLeaf',
}

/**
 * 懒加载回调
 *
 * ⚠️ `resolve` 在成功、失败、空数组三种情况下都要调 —— 否则永远转圈。
 */
async function handleLoad(
  node: unknown,
  resolve: (data: unknown[]) => void,
): Promise<void> {
  // level 0 = 根节点本身，它请求的是根目录的内容
  const level = (node as { level?: number } | null)?.level ?? 0
  const parentId = level === 0 ? DRIVE_ROOT_ID : ((node as { key?: number }).key ?? DRIVE_ROOT_ID)

  try {
    const res = await getAdminTree(parentId)
    loadError.value = false
    resolve(
      res.items
        // ⚠️ **只列目录** —— 目标必须是目录（契约 §1.7）
        .filter((item) => item.kind === 'dir')
        .map((item) => ({
          id: item.id,
          label: item.name,
          // ⚠️ 后台树不剪枝，`hasChildren` 是真实口径（与 `DriveTree.vue` 一致）
          isLeaf: item.hasChildren !== true,
        })),
    )
  } catch {
    loadError.value = true
    resolve([])
  }
}

/**
 * 目标目录的说明
 *
 * 根目录恒为公开（契约 §2.2），移到根目录 = 移到公开目录。
 */
const targetHint = computed(() => {
  if (target.value === DRIVE_ROOT_ID) return '根目录（对访客公开）'
  return '目标目录 ID：' + String(target.value)
})

/** 目标是否还没选 —— 未选时禁用提交，避免提交空目标 */
const noTarget = computed(() => target.value === null || target.value === undefined)

function handleSubmit(): void {
  if (props.submitting) return
  if (noTarget.value) return
  emit('submit', target.value)
}
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    title="移动节点"
    :width="dialogWidth"
    append-to-body
    @update:model-value="emit('update:modelValue', $event)"
  >
    <div v-if="node" class="drive-move">
      <p class="drive-move__lead">将移动「{{ node.name }}」到：</p>
      <p class="drive-move__path">当前路径：/{{ node.path }}</p>

      <label class="drive-move__label" for="drive-move-target">目标目录</label>
      <el-tree-select
        id="drive-move-target"
        v-model="target"
        class="drive-move__select"
        :data="TREE_DATA"
        :props="treeProps"
        :node-key="NODE_KEY"
        lazy
        :load="handleLoad"
        check-strictly
        :render-after-expand="false"
        placeholder="选择目标目录"
      >
        <template #default="{ data }">
          <span class="drive-move__option">{{ data.label }}</span>
        </template>
      </el-tree-select>

      <p v-if="loadError" class="drive-move__error">
        目录列表加载失败，请关闭对话框后重试。
      </p>

      <p class="drive-move__hint">{{ targetHint }}</p>
      <p class="drive-move__hint drive-move__hint--root">
        提示：根目录对访客公开。要一步移到公开目录，请用列表里的「移到公开目录」。
      </p>
    </div>

    <template #footer>
      <el-button :disabled="submitting" @click="emit('update:modelValue', false)">取消</el-button>
      <el-button
        type="primary"
        :loading="submitting"
        :disabled="noTarget"
        @click="handleSubmit"
      >
        确定
      </el-button>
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
}

.drive-move__option {
  font-size: var(--font-size-body);
  color: var(--color-text-primary);
}

.drive-move__hint {
  margin-top: var(--space-2);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.drive-move__hint--root {
  color: var(--color-text-placeholder);
}

.drive-move__error {
  margin-top: var(--space-2);
  font-size: var(--font-size-micro);
  color: var(--color-danger);
}
</style>
