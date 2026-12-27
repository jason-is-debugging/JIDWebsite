<script setup lang="ts">
import { computed, ref } from 'vue'
import { useDialogWidth } from '@/composables/useDialogWidth'

/**
 * 40005 冲突对话框 —— 「用我的覆盖」/「载入最新」
 *
 * ⚠️ **「用我的覆盖」必须二次确认** —— 它会抹掉服务端的改动
 *    （契约 §2.4.1 明确要求）。
 *
 * ⚠️ **「载入最新」会丢弃本地内容** —— 按钮文案要明确，
 *    不能写「刷新」这种轻描淡写的词。
 *
 * ⚠️ **自动保存的冲突不弹这个框** —— 频繁保存会一直弹，打断写作。
 *    只有手动保存冲突才弹（由页面层控制何时打开）。
 */

const props = withDefaults(
  defineProps<{
    /** 是否显示 */
    modelValue: boolean
    /** 服务端当前的版本号 */
    currentRevision: number | null
    /** 前端带上去的版本号 */
    expectedRevision: number | null
    /** 覆盖确认中 */
    submitting?: boolean
  }>(),
  {
    submitting: false,
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  /** 用我的内容覆盖 */
  overwrite: []
  /** 载入最新版本 */
  reload: []
}>()

/** 覆盖二次确认 —— 两步 */
const confirmingOverwrite = ref(false)

/**
 * 弹窗宽度 —— 移动端全屏
 *
 * ⚠️ **480px 在 375px 视口下必然溢出** —— 三个按钮会被挤到一屏之外。
 */
const dialogWidth = useDialogWidth('480px')

/**
 * 二次确认的警告文案
 *
 * ⚠️ **要写明具体版本号** —— 「服务端的改动会丢失」太抽象，
 *    「服务端 v5 的改动会丢失」可核对。
 *
 * ⚠️ **必须补一句「你的本地内容会保留」** ——
 *    只说坏处，管理员会以为**自己也要损失内容**。
 *    实际上他只损失别人的改动。这句话是这个对话框里最重要的一句。
 */
const overwriteWarning = computed(() => {
  const theirs = props.currentRevision ?? '?'
  const mine = props.expectedRevision ?? '?'
  return `服务端 v${theirs} 的改动会丢失，且无法撤销。你的本地内容（v${mine}）会保留。`
})

/** 关闭时重置确认状态 */
function close(): void {
  confirmingOverwrite.value = false
  emit('update:modelValue', false)
}

/** 第一次点「用我的覆盖」→ 进入确认态 */
function onOverwriteClick(): void {
  if (!confirmingOverwrite.value) {
    confirmingOverwrite.value = true
    return
  }
  confirmingOverwrite.value = false
  emit('overwrite')
}
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    title="内容冲突"
    :width="dialogWidth"
    :close-on-click-modal="false"
    @update:model-value="close"
  >
    <el-alert
      type="warning"
      :closable="false"
      show-icon
      title="这篇文章在你编辑期间已被修改"
    />

    <div class="article-conflict__versions">
      <div class="article-conflict__version">
        <span class="article-conflict__label">你的版本</span>
        <span class="article-conflict__value article-conflict__value--mine">v{{ expectedRevision ?? '?' }}</span>
      </div>
      <div class="article-conflict__version">
        <span class="article-conflict__label">服务端当前版本</span>
        <span class="article-conflict__value article-conflict__value--theirs">
          v{{ currentRevision ?? '?' }}
        </span>
      </div>
    </div>

    <!--
      ⚠️ **覆盖二次确认** —— 会抹掉服务端的改动。
      ⚠️ **红条要写清「谁的什么会丢、谁的什么会留」** ——
         只说坏处，管理员会以为自己也要损失内容。
    -->
    <el-alert
      v-if="confirmingOverwrite"
      type="error"
      :closable="false"
      show-icon
      title="确定要用本地内容覆盖服务端版本吗？"
      :description="overwriteWarning"
    />

    <p class="article-conflict__hint">
      「载入最新版本」会丢弃你当前的编辑内容；「用我的内容覆盖」会保留你的内容并抹掉服务端的改动。
    </p>

    <template #footer>
      <el-button @click="close">取消</el-button>
      <el-button @click="emit('reload')">载入最新版本</el-button>
      <el-button :type="confirmingOverwrite ? 'danger' : 'primary'" :loading="submitting" @click="onOverwriteClick">
        {{ confirmingOverwrite ? '确认覆盖服务端版本' : '用我的内容覆盖' }}
      </el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.article-conflict__versions {
  display: flex;
  gap: var(--space-6);
  margin: var(--space-4) 0;
}

.article-conflict__version {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.article-conflict__label {
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.article-conflict__value {
  font-size: var(--font-size-h3);
  font-weight: 600;
  color: var(--color-text-primary);
}

/*
 * ⚠️ **两个版本号用不同颜色** —— 让两者的角色一眼分明：
 *    「你的版本」= 当前编辑器里的内容（主色），
 *    「服务端当前版本」= 冲突源（危险色）。
 */
.article-conflict__value--mine {
  color: var(--color-primary);
}

.article-conflict__value--theirs {
  color: var(--color-danger);
}

.article-conflict__hint {
  margin: 0;
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
  line-height: var(--line-height-caption);
}
</style>
