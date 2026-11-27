<script setup lang="ts">
import { computed, ref } from 'vue'
import { ElMessageBox } from 'element-plus'

/**
 * 图片字段编辑器（Logo / 头像）
 *
 * ⚠️ 契约缺口 G-1：backend-lead §六 B-07 明确「站点素材上传接口本阶段不定义」，
 * 因此这里采用**路径填写**为主、上传按钮置灰的降级方案。
 * 待后端补出 POST /api/admin/site-assets 后，只需替换上传动作的实现，
 * 对外接口（props / emits）保持不变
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
    placeholder: '/api/site-assets/logo.png 或 https://...',
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: string | null]
}>()

/** 上传接口在契约中未定义，这里置灰并说明原因 */
const UPLOAD_AVAILABLE = false

/** 本地校验的错误提示 */
const localError = ref('')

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
      </div>

      <div class="image-uploader__controls">
        <el-input
          :model-value="modelValue ?? ''"
          :placeholder="placeholder"
          :maxlength="512"
          clearable
          @update:model-value="onInput"
        />
        <p v-if="localError" class="image-uploader__error">{{ localError }}</p>

        <div class="image-uploader__buttons">
          <el-upload
            v-if="UPLOAD_AVAILABLE"
            :show-file-list="false"
            :auto-upload="false"
            action="#"
          >
            <el-button size="small">选择图片</el-button>
          </el-upload>
          <el-button
            v-else
            size="small"
            disabled
            title="站点素材上传接口尚未在契约中定义，暂以填写路径替代"
          >
            上传（接口待定）
          </el-button>

          <el-button v-if="hasImage" size="small" type="danger" plain @click="clear">
            移除
          </el-button>
        </div>

        <p class="image-uploader__hint">
          支持站内相对路径或 http(s) 完整链接，上传接口待后端契约补充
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
