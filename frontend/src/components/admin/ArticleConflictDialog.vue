<script setup lang="ts">
import { ref } from 'vue'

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
    width="480px"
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
        <span class="article-conflict__value">v{{ expectedRevision ?? '?' }}</span>
      </div>
      <div class="article-conflict__version">
        <span class="article-conflict__label">服务端当前版本</span>
        <span class="article-conflict__value">v{{ currentRevision ?? '?' }}</span>
      </div>
    </div>

    <!-- ⚠️ **覆盖二次确认** —— 会抹掉服务端的改动 -->
    <el-alert
      v-if="confirmingOverwrite"
      type="error"
      :closable="false"
      show-icon
      title="确定要覆盖服务端的内容吗？"
      description="服务端的改动会丢失，且无法撤销。"
    />

    <p class="article-conflict__hint">
      「载入最新版本」会丢弃你当前的编辑内容；「用我的内容覆盖」会保留你的内容并抹掉服务端的改动。
    </p>

    <template #footer>
      <el-button @click="close">取消</el-button>
      <el-button @click="emit('reload')">载入最新版本</el-button>
      <el-button :type="confirmingOverwrite ? 'danger' : 'primary'" :loading="submitting" @click="onOverwriteClick">
        {{ confirmingOverwrite ? '确认覆盖' : '用我的内容覆盖' }}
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

.article-conflict__hint {
  margin: 0;
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
  line-height: var(--line-height-caption);
}
</style>
