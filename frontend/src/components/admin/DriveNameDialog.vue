<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useDialogWidth } from '@/composables/useDialogWidth'

/**
 * 新建文件夹 / 重命名对话框
 *
 * 同一个组件两个模式 —— 两处逻辑完全一样（一个输入框 + 一次提交），
 * 拆成两个组件只是把同样的代码抄一遍。
 *
 * ⚠️ **新建节点的权限恒为 inherit**（不是 public）——
 *    后端决定的，前端不传权限字段。建完后提示「继承自 XXX」。
 */

const props = defineProps<{
  /** 对话框开关 */
  modelValue: boolean
  /** create = 新建文件夹；rename = 重命名 */
  mode: 'create' | 'rename'
  /** 重命名时的原名 */
  initialName?: string
  /** 目标目录路径 —— 新建时显示「创建到：」 */
  targetPath?: string
  /** 提交中 */
  submitting?: boolean
  /** 字段级错误 —— 后端 50002 重名 / 50007 名称非法 */
  fieldError?: string
}>()

const emit = defineEmits<{
  'update:modelValue': [boolean]
  /** 提交名称 */
  submit: [name: string]
}>()

/** 输入值 */
const name = ref('')

/** 对话框打开时重置 —— 关闭后状态要重置 */
watch(
  () => props.modelValue,
  (open) => {
    if (!open) return
    name.value = props.mode === 'rename' ? (props.initialName ?? '') : ''
  },
)

/** 标题 */
const title = computed(() => (props.mode === 'create' ? '新建文件夹' : '重命名'))

/** 弹窗宽度 —— 移动端全屏（UI §6.2） */
const dialogWidth = useDialogWidth('480px')

/** 是否可提交 —— 空名不给提交 */
const canSubmit = computed(() => name.value.trim().length > 0)

function handleSubmit(): void {
  if (!canSubmit.value || props.submitting) return
  emit('submit', name.value.trim())
}
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    :title="title"
    :width="dialogWidth"
    append-to-body
    @update:model-value="emit('update:modelValue', $event)"
  >
    <!--
      ⚠️ **根目录的路径是空串**（契约 §2.2：根节点 path = ""），
         所以不能用 `v-if="targetPath"` 判断显不显示 ——
         在根目录下建目录时这一行会整个消失，管理员不知道建在哪。
         空路径显示「根目录」。
    -->
    <p v-if="mode === 'create'" class="drive-name__target">
      创建到：/{{ targetPath || '根目录' }}
    </p>

    <label class="drive-name__label" for="drive-name-input">名称</label>
    <input
      id="drive-name-input"
      v-model="name"
      class="drive-name__input"
      type="text"
      maxlength="255"
      placeholder="请输入名称"
      @keyup.enter="handleSubmit"
    />

    <!-- 字段级错误 —— 重名 / 名称非法 -->
    <p v-if="fieldError" class="drive-name__error">{{ fieldError }}</p>

    <p v-else class="drive-name__hint">
      不能包含路径分隔符或 &lt; &gt; : " | ? * 等字符。
    </p>

    <template #footer>
      <el-button :disabled="submitting" @click="emit('update:modelValue', false)">取消</el-button>
      <el-button type="primary" :disabled="!canSubmit" :loading="submitting" @click="handleSubmit">
        确定
      </el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.drive-name__target {
  margin-bottom: var(--space-3);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.drive-name__label {
  display: block;
  margin-bottom: var(--space-2);
  font-size: var(--font-size-body);
  color: var(--color-text-regular);
}

.drive-name__input {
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

.drive-name__input:focus {
  outline: 2px solid var(--color-primary);
  outline-offset: -1px;
  border-color: var(--color-primary);
}

.drive-name__error {
  margin-top: var(--space-2);
  font-size: var(--font-size-caption);
  color: var(--color-danger);
}

.drive-name__hint {
  margin-top: var(--space-2);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}
</style>
