<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { uploadDriveFile } from '@/api/driveAdmin'
import { ApiCode, ApiError } from '@/types/common'
import { formatBytes } from '@/utils/driveTree'
import type { DriveNodeAdmin } from '@/types/drive'

/**
 * 后台上传对话框
 *
 * ⚠️ **契约限定单文件**（一次只接受一个 `file` 字段）——
 *    多文件是前端编排的 N 次单文件请求，不是一个多文件请求。
 *    所以 `multiple` 是关的，选择器一次只让用户选一个。
 *
 * ⚠️ **上传成功后必须提示「继承自 XXX」**（契约 B-29）——
 *    新文件默认 inherit 而不是 public，这是管理员最容易误解的点。
 */

const props = defineProps<{
  /** 对话框开关 */
  modelValue: boolean
  /** 目标目录 ID */
  targetDirId: number
  /** 目标目录完整路径 —— 显示「上传到：」 */
  targetPath: string
}>()

const emit = defineEmits<{
  'update:modelValue': [boolean]
  /** 上传成功 —— 传新建的节点，页面层据此刷新列表与树 */
  done: [node: DriveNodeAdmin]
}>()

/** 待上传的文件 */
const file = ref<File | null>(null)

/** 上传中 */
const uploading = ref(false)

/** 已上传字节 */
const loaded = ref(0)

/** 总字节。0 = 未知（浏览器没给 Content-Length） */
const total = ref(0)

/** 失败文案 */
const errorMessage = ref('')

/** 契约 §1.5：单文件最大 100 MB */
const MAX_SIZE_MB = 100

/** 进度百分比。total 未知时为 -1 —— 显示不确定态而不是 0% 一直不动 */
const percent = computed(() => {
  if (total.value <= 0) return -1
  return Math.min(100, Math.round((loaded.value / total.value) * 100))
})

/** 已上传量的可读文案 */
const progressText = computed(() => {
  if (total.value <= 0) return `已上传 ${formatBytes(loaded.value)}`
  return `已上传 ${formatBytes(loaded.value)} / ${formatBytes(total.value)}`
})

/** 对话框关闭时重置状态 */
watch(
  () => props.modelValue,
  (open) => {
    if (!open) reset()
  },
)

function reset(): void {
  file.value = null
  uploading.value = false
  loaded.value = 0
  total.value = 0
  errorMessage.value = ''
}

/** 选择文件 —— 拖拽与点击选择共用 */
function onFileChange(uploadFile: File): void {
  errorMessage.value = ''
  if (uploadFile.size > MAX_SIZE_MB * 1024 * 1024) {
    errorMessage.value = `文件不能超过 ${MAX_SIZE_MB} MB`
    file.value = null
    return
  }
  file.value = uploadFile
  loaded.value = 0
  total.value = uploadFile.size
}

/** el-upload 的自定义入口 —— 吞掉它自己的上传流程，真正的请求走 api/ 层 */
async function handleRequest(options: { file: File }): Promise<void> {
  await startUpload(options.file)
}

/**
 * 执行上传
 *
 * 失败文案里**主动说「本次上传未留下半截文件」**（契约 §1.5 边界 2）——
 * 管理员才敢点重试。
 */
async function startUpload(target: File): Promise<void> {
  if (uploading.value) return
  uploading.value = true
  loaded.value = 0
  total.value = target.size
  errorMessage.value = ''

  try {
    const node = await uploadDriveFile(props.targetDirId, target, (bytes, size) => {
      loaded.value = bytes
      total.value = size
    })
    emit('done', node)
    emit('update:modelValue', false)
  } catch (err) {
    errorMessage.value = describeError(err)
  } finally {
    uploading.value = false
  }
}

/** 错误码 → 用户可读文案 */
function describeError(err: unknown): string {
  if (!(err instanceof ApiError)) return '上传失败，网络中断，本次上传未完成，可以重试。'

  switch (err.code) {
    case ApiCode.NAME_CONFLICT:
      return '同级目录下已存在同名文件。换个名字，或先删除已有文件。'
    case ApiCode.INVALID_FILE_NAME:
      return '文件名不合法。文件名不能包含路径分隔符或 < > : " | ? * 等字符。'
    case ApiCode.PAYLOAD_TOO_LARGE:
      return `文件大小不能超过 ${MAX_SIZE_MB} MB。`
    case ApiCode.PARAM_MISSING:
      return '请先选择要上传的文件。'
    case ApiCode.INTERNAL_ERROR:
      return '服务器内部错误，请稍后再试。本次上传未留下半截文件，可以重试。'
    default:
      return `${err.message}。本次上传未留下半截文件，可以重试。`
  }
}
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    title="上传文件"
    width="560px"
    append-to-body
    @update:model-value="emit('update:modelValue', $event)"
  >
    <p class="drive-upload__target">上传到：/{{ targetPath }}</p>

    <!-- 选择区（未上传时） -->
    <div v-if="!uploading && !file" class="drive-upload__drop">
      <el-upload
        drag
        :multiple="false"
        :show-file-list="false"
        :http-request="handleRequest"
        @change="onFileChange($event.raw)"
      >
        <el-icon class="drive-upload__drop-icon"><UploadFilled /></el-icon>
        <p class="drive-upload__drop-text">拖拽文件到此处，或点击选择</p>
        <p class="drive-upload__drop-hint">单个文件，最大 {{ MAX_SIZE_MB }} MB</p>
      </el-upload>
    </div>

    <!-- 已选文件 / 上传中 -->
    <div v-else class="drive-upload__progress">
      <div class="drive-upload__file">
        <span class="drive-upload__file-name">{{ file?.name }}</span>
        <span class="drive-upload__file-size">{{ formatBytes(file?.size ?? 0) }}</span>
      </div>

      <el-progress
        :percentage="percent"
        :indeterminate="percent < 0"
        :stroke-width="4"
        :status="errorMessage ? 'exception' : undefined"
      />

      <p v-if="!errorMessage" class="drive-upload__progress-text">{{ progressText }}</p>

      <!-- 失败：换文件重试 -->
      <div v-if="errorMessage" class="drive-upload__error">
        <p class="drive-upload__error-text">⛔ {{ errorMessage }}</p>
        <el-button size="small" @click="reset">换一个文件</el-button>
      </div>
    </div>

    <template #footer>
      <el-button :disabled="uploading" @click="emit('update:modelValue', false)">取消</el-button>
      <el-button
        type="primary"
        :disabled="!file || uploading"
        :loading="uploading"
        @click="file && startUpload(file)"
      >
        开始上传
      </el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.drive-upload__target {
  margin-bottom: var(--space-3);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.drive-upload__drop {
  padding: var(--space-2);
  border: 1px dashed var(--color-border);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-subtle);
}

.drive-upload__drop-icon {
  font-size: 40px;
  color: var(--color-text-placeholder);
}

.drive-upload__drop-text {
  margin-top: var(--space-2);
  font-size: var(--font-size-body);
  color: var(--color-text-regular);
}

.drive-upload__drop-hint {
  margin-top: var(--space-1);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.drive-upload__file {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: var(--space-3);
  margin-bottom: var(--space-2);
  font-size: var(--font-size-body);
  color: var(--color-text-primary);
}

.drive-upload__file-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.drive-upload__file-size {
  flex-shrink: 0;
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
  font-variant-numeric: tabular-nums;
}

.drive-upload__progress-text {
  margin-top: var(--space-1);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
  font-variant-numeric: tabular-nums;
}

.drive-upload__error {
  margin-top: var(--space-3);
  padding: var(--space-3);
  border-left: 3px solid var(--color-danger);
  border-radius: var(--radius-sm);
  background-color: var(--color-danger-light-9);
}

.drive-upload__error-text {
  margin-bottom: var(--space-2);
  font-size: var(--font-size-caption);
  color: var(--color-text-primary);
}

@media (max-width: 767px) {
  /* 移动端：全屏弹窗 */
  .drive-upload__drop {
    padding: var(--space-4) var(--space-3);
  }
}
</style>
