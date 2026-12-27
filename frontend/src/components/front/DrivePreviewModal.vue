<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import MarkdownView from '@/components/markdown/MarkdownView.vue'
import { buildContentUrl, buildDownloadUrl, resolveApiPath } from '@/api/drive'
import { ApiCode, ApiError } from '@/types/common'
import { normalizeCode } from '@/utils/error'
import { useMediaQuery } from '@/composables/useMediaQuery'
import type { PublicDriveNode } from '@/types/drive'
import type { PreviewDetail, PreviewKind } from '@/api/phaseFour'

/**
 * 统一文件预览弹窗 —— 图片 / Markdown / 音视频（N-03..N-06）
 *
 * ⚠️ Markdown 必须走全站唯一的 MarkdownView，不另引渲染库。
 * ⚠️ 目录内左右切换、ESC 关闭、点遮罩关闭；资源加载失败显示友好提示。
 * ⚠️ 权限不足统一按 404 语义处理，不泄露文件存在性。
 */

const props = defineProps<{
  /** 当前预览的文件；null = 关闭 */
  modelValue: PublicDriveNode | null
  /** 当前目录内的所有文件 —— 左右切换用 */
  siblings: PublicDriveNode[]
  /** 文件详情接口（访客 / 后台各自注入） */
  previewApi: (id: number) => Promise<PreviewDetail>
}>()

const emit = defineEmits<{
  'update:modelValue': [node: PublicDriveNode | null]
}>()

const isMobile = useMediaQuery('(max-width: 767px)')

const markdownText = ref('')
const loading = ref(false)
const errorMessage = ref<string | null>(null)
const scale = ref(1)
const rotation = ref(0)

/** 当前文件在 siblings 中的位置 */
const currentIndex = computed(() => {
  const current = props.modelValue
  if (current === null) return -1
  return props.siblings.findIndex((i) => i.id === current.id)
})

const hasPrev = computed(() => currentIndex.value > 0)
const hasNext = computed(
  () => currentIndex.value >= 0 && currentIndex.value < props.siblings.length - 1,
)

/** 按 MIME / 扩展名判断预览类型 */
const previewKind = computed<PreviewKind>(() => {
  const node = props.modelValue
  if (!node) return 'unsupported'
  const mime = node.mime ?? ''
  if (mime.startsWith('image/')) return 'image'
  if (mime.startsWith('video/')) return 'video'
  if (mime.startsWith('audio/')) return 'audio'
  const ext = node.name.includes('.') ? node.name.split('.').pop()?.toLowerCase() ?? '' : ''
  if (['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'svg'].includes(ext)) return 'image'
  if (['mp4', 'webm', 'ogg', 'mov'].includes(ext)) return 'video'
  if (['mp3', 'wav', 'flac', 'm4a'].includes(ext)) return 'audio'
  if (ext === 'md' || mime === 'text/markdown' || mime === 'text/x-markdown') return 'markdown'
  return 'unsupported'
})

/** 内联预览地址 —— 已含 /api 前缀，不拼 baseURL */
const contentUrl = computed(() => {
  const node = props.modelValue
  if (!node) return ''
  return resolveApiPath(buildContentUrl(node.id))
})

const downloadUrl = computed(() => {
  const node = props.modelValue
  if (!node) return ''
  return resolveApiPath(buildDownloadUrl(node.id))
})

/** 每次切换文件都重置缩放、旋转与错误态 */
watch(
  () => props.modelValue?.id,
  async (id) => {
    scale.value = 1
    rotation.value = 0
    errorMessage.value = null
    markdownText.value = ''
    if (id === undefined) return
    if (previewKind.value === 'markdown') {
      await loadMarkdown(id)
    }
  },
)

async function loadMarkdown(id: number): Promise<void> {
  loading.value = true
  errorMessage.value = null
  try {
    const detail = await props.previewApi(id)
    const raw = 'contentUrl' in detail ? detail.contentUrl : buildContentUrl(id)
    if (!raw) {
      errorMessage.value = '文件内容加载失败，请稍后再试'
      return
    }
    const response = await fetch(resolveApiPath(raw))
    if (!response.ok) {
      errorMessage.value = response.status === 404 ? '文件不存在或不可访问' : '文件内容加载失败'
      return
    }
    markdownText.value = await response.text()
  } catch (err) {
    if (err instanceof ApiError && normalizeCode(err.code) === ApiCode.RESOURCE_NOT_VISIBLE) {
      errorMessage.value = '文件不存在或不可访问'
    } else {
      errorMessage.value = '文件内容加载失败，请稍后再试'
    }
  } finally {
    loading.value = false
  }
}

function close(): void {
  emit('update:modelValue', null)
}

function switchTo(index: number): void {
  if (index < 0 || index >= props.siblings.length) return
  emit('update:modelValue', props.siblings[index])
}

function prev(): void {
  if (hasPrev.value) switchTo(currentIndex.value - 1)
}

function next(): void {
  if (hasNext.value) switchTo(currentIndex.value + 1)
}

function zoom(delta: number): void {
  scale.value = Math.min(3, Math.max(0.5, Number((scale.value + delta).toFixed(2))))
}

function rotate(): void {
  rotation.value = (rotation.value + 90) % 360
}

function onKeydown(e: KeyboardEvent): void {
  if (props.modelValue === null) return
  if (e.key === 'Escape') close()
  if (e.key === 'ArrowLeft') prev()
  if (e.key === 'ArrowRight') next()
}

watch(
  () => props.modelValue !== null,
  (open) => {
    if (open) window.addEventListener('keydown', onKeydown)
    else window.removeEventListener('keydown', onKeydown)
  },
  { immediate: true },
)

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
})

function onImageError(): void {
  errorMessage.value = '图片加载失败或无权访问'
}

function onMediaError(): void {
  errorMessage.value = '音视频加载失败或无权访问'
}
</script>

<template>
  <div v-if="modelValue" class="drive-preview" role="dialog" aria-modal="true" :aria-label="modelValue.name">
    <div class="drive-preview__backdrop" @click="close" />

    <div class="drive-preview__shell" :class="{ 'drive-preview__shell--mobile': isMobile }">
      <header class="drive-preview__head">
        <h2 class="drive-preview__title" :title="modelValue.name">{{ modelValue.name }}</h2>
        <div class="drive-preview__tools">
          <template v-if="previewKind === 'image'">
            <el-button size="small" aria-label="缩小" @click="zoom(-0.25)">−</el-button>
            <span class="drive-preview__zoom">{{ Math.round(scale * 100) }}%</span>
            <el-button size="small" aria-label="放大" @click="zoom(0.25)">＋</el-button>
            <el-button size="small" aria-label="旋转" @click="rotate">旋转</el-button>
          </template>
          <a class="drive-preview__download" :href="downloadUrl" :download="modelValue.name">下载</a>
          <el-button size="small" aria-label="关闭预览" @click="close">关闭</el-button>
        </div>
      </header>

      <div class="drive-preview__body">
        <button
          v-if="hasPrev"
          type="button"
          class="drive-preview__nav drive-preview__nav--prev"
          aria-label="上一个文件"
          @click="prev"
        >
          ‹
        </button>

        <div class="drive-preview__stage">
          <p v-if="errorMessage" class="drive-preview__error">{{ errorMessage }}</p>

          <p v-else-if="previewKind === 'markdown' && loading" class="drive-preview__hint">
            正在加载内容…
          </p>

          <div v-else-if="previewKind === 'markdown'" class="drive-preview__markdown">
            <MarkdownView :source="markdownText" />
          </div>

          <img
            v-else-if="previewKind === 'image' && !errorMessage"
            :src="contentUrl"
            :alt="modelValue.name"
            class="drive-preview__image"
            :style="{ transform: `scale(${scale}) rotate(${rotation}deg)` }"
            @error="onImageError"
          />

          <video
            v-else-if="previewKind === 'video' && !errorMessage"
            :src="contentUrl"
            controls
            preload="metadata"
            class="drive-preview__media"
            @error="onMediaError"
          />

          <audio
            v-else-if="previewKind === 'audio' && !errorMessage"
            :src="contentUrl"
            controls
            preload="metadata"
            class="drive-preview__audio"
            @error="onMediaError"
          />

          <p v-else-if="!errorMessage" class="drive-preview__hint">
            此类型暂不支持在线预览，可点击右上角下载查看。
          </p>
        </div>

        <button
          v-if="hasNext"
          type="button"
          class="drive-preview__nav drive-preview__nav--next"
          aria-label="下一个文件"
          @click="next"
        >
          ›
        </button>
      </div>

      <footer v-if="siblings.length > 1" class="drive-preview__foot">
        {{ currentIndex + 1 }} / {{ siblings.length }}
      </footer>
    </div>
  </div>
</template>

<style scoped>
.drive-preview {
  position: fixed;
  inset: 0;
  z-index: var(--layout-z-modal);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--space-5);
}

.drive-preview__backdrop {
  position: absolute;
  inset: 0;
  background-color: var(--color-overlay);
}

.drive-preview__shell {
  position: relative;
  display: flex;
  flex-direction: column;
  width: min(1000px, 100%);
  height: min(84vh, 760px);
  border-radius: var(--radius-lg);
  background-color: var(--color-bg-surface);
  box-shadow: var(--shadow-3);
  overflow: hidden;
}

.drive-preview__head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  flex-shrink: 0;
  padding: var(--space-3) var(--space-5);
  border-bottom: 1px solid var(--color-border-lighter);
}

.drive-preview__title {
  margin: 0;
  font-size: var(--font-size-body-lg);
  color: var(--color-text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.drive-preview__tools {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-shrink: 0;
}

.drive-preview__zoom {
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
  font-variant-numeric: tabular-nums;
}

.drive-preview__download {
  font-size: var(--font-size-caption);
  color: var(--color-primary);
}

.drive-preview__body {
  flex: 1;
  min-height: 0;
  display: flex;
  align-items: center;
}

.drive-preview__stage {
  flex: 1;
  min-width: 0;
  height: 100%;
  overflow: auto;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--space-4);
  background-color: var(--color-bg-subtle);
}

.drive-preview__image {
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
  transition: transform var(--duration-fast) var(--ease-standard);
}

.drive-preview__media {
  max-width: 100%;
  max-height: 100%;
}

.drive-preview__audio {
  width: min(480px, 100%);
}

.drive-preview__markdown {
  width: 100%;
  align-self: flex-start;
  padding: var(--space-5);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
}

.drive-preview__error {
  font-size: var(--font-size-body);
  color: var(--color-danger);
  text-align: center;
}

.drive-preview__hint {
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
  text-align: center;
}

.drive-preview__nav {
  flex-shrink: 0;
  width: 44px;
  height: 64px;
  border: none;
  background: transparent;
  color: var(--color-text-regular);
  font-size: 32px;
  cursor: pointer;
}

.drive-preview__nav:hover {
  color: var(--color-primary);
}

.drive-preview__foot {
  flex-shrink: 0;
  padding: var(--space-2) var(--space-5);
  text-align: center;
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
  font-variant-numeric: tabular-nums;
}

@media (max-width: 767px) {
  .drive-preview {
    padding: 0;
  }

  .drive-preview__shell {
    width: 100%;
    height: 100%;
    border-radius: 0;
  }

  .drive-preview__nav {
    position: absolute;
    top: 50%;
    width: 36px;
    height: 48px;
    background-color: var(--color-bg-surface);
  }

  .drive-preview__nav--prev {
    left: 0;
  }

  .drive-preview__nav--next {
    right: 0;
  }
}
</style>
