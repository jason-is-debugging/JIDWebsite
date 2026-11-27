<script setup lang="ts">
import { computed, ref } from 'vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import type { UploadRequestOptions } from 'element-plus'
import { uploadSiteAsset } from '@/api/siteConfig'
import { ApiError } from '@/types/common'

/**
 * 图片字段编辑器（Logo / 头像）
 *
 * 上传走契约 §3.6.1 的 `POST /api/admin/site-assets`（multipart，字段名 `file`）。
 *
 * ⚠️ 上传返回的 `url` **已以 `/api/` 开头**，是可直接用于 `<img :src>` 的站内相对路径。
 *    **不要再拼 baseURL** —— 会变成 `/api/api/site-assets/...`。
 *
 * 路径填写仍然保留：外链图片（http(s)）没法上传，只能填地址。
 */

const props = withDefaults(
  defineProps<{
    /** 当前图片地址 */
    modelValue: string | null
    /** 字段标签 */
    label: string
    /** 圆形头像样式 */
    circle?: boolean
    /** 允许的输入提示 */
    placeholder?: string
  }>(),
  {
    circle: false,
    placeholder: '/api/site-assets/logo.png 或 https://…',
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: string | null]
  /** 上传失败，payload 为可读文案 */
  error: [message: string]
}>()

/** 本地校验的错误提示 */
const localError = ref('')
/** 上传中 —— 禁止重复上传 */
const uploading = ref(false)

/** 契约 §3.6.1：单文件 ≤ 5 MiB */
const MAX_SIZE_MB = 5
/** 契约 §3.6.1：允许的 MIME 类型 */
const ALLOWED_TYPES = ['image/jpeg', 'image/png', 'image/webp', 'image/gif']

const hasImage = computed(() => Boolean(props.modelValue))

/** 校验站内相对路径或 http(s) URL —— 与契约 §3.5.3 的后端校验规则一致 */
function validate(value: string): boolean {
  const trimmed = value.trim()
  if (!trimmed) {
    localError.value = ''
    return true
  }
  const isRelative = trimmed.startsWith('/') && !trimmed.startsWith('//')
  const isHttp = /^https?:\/\//i.test(trimmed)
  if (!isRelative && !isHttp) {
    localError.value = '请输入以 / 开头的站内路径，或以 http(s):// 开头的完整链接'
    return false
  }
  if (trimmed.length > 512) {
    localError.value = '地址长度不能超过 512 个字符'
    return false
  }
  localError.value = ''
  return true
}

function onInput(value: string): void {
  if (!validate(value)) return
  emit('update:modelValue', value.trim() || null)
}

/** 清除图片 —— 危险操作，二次确认 */
async function clear(): Promise<void> {
  try {
    await ElMessageBox.confirm('确定要移除这张图片吗？移除后前台将使用占位样式。', '移除图片', {
      type: 'warning',
      confirmButtonText: '移除',
      cancelButtonText: '取消',
    })
  } catch {
    // 用户取消，保持原值
    return
  }
  localError.value = ''
  emit('update:modelValue', null)
}

/**
 * 上传前的本地校验
 *
 * 前端先拦一道：类型与大小不合格的文件根本不用发到后端
 */
function checkFile(file: File): string {
  if (!ALLOWED_TYPES.includes(file.type)) {
    return '只支持 JPG / PNG / WebP / GIF 格式的图片'
  }
  if (file.size > MAX_SIZE_MB * 1024 * 1024) {
    return `图片不能超过 ${MAX_SIZE_MB} MB`
  }
  return ''
}

/**
 * el-upload 的自定义上传入口
 *
 * el-upload 传进来的 requestOptions.file 已经是 File，
 * 这里接住它转交给 doUpload，并吞掉 el-upload 自己的上传流程 ——
 * 真正的请求走 api/ 层的 uploadSiteAsset。
 */
async function handleRequest(options: UploadRequestOptions): Promise<void> {
  await doUpload(options.file)
}

/**
 * 真正执行上传
 *
 * 只在**上传成功后**才写字段值。失败时保留原图，只提示错误 —— 不写空值
 */
async function doUpload(file: File): Promise<void> {
  const invalid = checkFile(file)
  if (invalid) {
    localError.value = invalid
    emit('error', invalid)
    return
  }

  uploading.value = true
  localError.value = ''
  try {
    const result = await uploadSiteAsset(file)
    // url 已是站内相对路径，直接用，不要拼 baseURL
    emit('update:modelValue', result.url)
    ElMessage.success('图片已上传，记得保存配置')
  } catch (err) {
    const message = err instanceof ApiError ? err.message : '上传失败，请稍后再试'
    localError.value = message
    emit('error', message)
  } finally {
    uploading.value = false
  }
}
</script>

<template>
  <div class="image-uploader">
    <span class="image-uploader__label">{{ label }}</span>

    <div class="image-uploader__body">
      <div
        class="image-uploader__preview"
        :class="{ 'image-uploader__preview--circle': circle }"
      >
        <img
          v-if="hasImage"
          :src="modelValue ?? ''"
          :alt="label"
          class="image-uploader__image"
        />
        <el-icon v-else class="image-uploader__placeholder">
          <Picture />
        </el-icon>
        <!-- 上传中遮罩 -->
        <div v-if="uploading" class="image-uploader__mask">
          <el-icon class="is-loading"><Loading /></el-icon>
        </div>
      </div>

      <div class="image-uploader__controls">
        <el-input
          :model-value="modelValue ?? ''"
          :placeholder="placeholder"
          :maxlength="512"
          clearable
          :disabled="uploading"
          @update:model-value="onInput"
        />
        <p v-if="localError" class="image-uploader__error">{{ localError }}</p>

        <div class="image-uploader__buttons">
          <el-upload
            :show-file-list="false"
            :disabled="uploading"
            accept="image/jpeg,image/png,image/webp,image/gif"
            :http-request="handleRequest"
          >
            <el-button size="small" :loading="uploading">上传图片</el-button>
          </el-upload>

          <el-button v-if="hasImage" size="small" type="danger" plain @click="clear">
            移除
          </el-button>
        </div>

        <p class="image-uploader__hint">
          支持上传图片，或直接填写站内路径 / http(s) 完整链接
        </p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.image-uploader {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.image-uploader__label {
  font-size: var(--font-size-body);
  font-weight: 500;
  color: var(--color-text-primary);
}

.image-uploader__body {
  display: flex;
  gap: var(--space-4);
  align-items: flex-start;
}

.image-uploader__preview {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  width: 120px;
  height: 120px;
  border: 1px dashed var(--color-border);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-subtle);
  overflow: hidden;
  transition: border-color var(--duration-fast) var(--ease-standard);
}

.image-uploader__preview--circle {
  border-radius: 50%;
}

.image-uploader__image {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.image-uploader__placeholder {
  font-size: 40px;
  color: var(--color-text-placeholder);
}

/* 上传中遮罩 —— 禁止重复上传 */
.image-uploader__mask {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background-color: rgb(255 255 255 / 70%);
  font-size: 24px;
  color: var(--color-primary);
}

.image-uploader__controls {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.image-uploader__buttons {
  display: flex;
  gap: var(--space-2);
}

.image-uploader__error {
  font-size: var(--font-size-micro);
  color: var(--color-danger);
}

.image-uploader__hint {
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

@media (max-width: 767px) {
  .image-uploader__body {
    flex-direction: column;
    align-items: center;
  }

  .image-uploader__controls {
    width: 100%;
  }
}
</style>
