<script setup lang="ts">
/**
 * 网盘文件图标 —— 按 MIME / 名称分类
 *
 * UI 设计 §五：Element Plus 没有文件夹图标，故用内联 SVG 且全站只此一套。
 * 线宽统一 1.6px，与 Element Plus 图标风格一致。
 */
withDefaults(
  defineProps<{
    /** 节点类型 */
    kind: 'file' | 'dir'
    /** MIME 类型。目录为 null */
    mime?: string | null
    /** 文件名 —— MIME 缺失时按扩展名兜底 */
    name?: string
  }>(),
  {
    mime: null,
    name: '',
  },
)

/** 按 MIME 与扩展名分类 */
function category(kind: 'file' | 'dir', mime: string | null, name: string): string {
  if (kind === 'dir') return 'dir'
  const type = mime ?? ''
  if (type.startsWith('image/')) return 'picture'
  if (type.startsWith('video/')) return 'video'
  if (type.startsWith('audio/')) return 'audio'
  if (type.startsWith('text/')) return 'doc'
  const ext = name.includes('.') ? name.split('.').pop()?.toLowerCase() ?? '' : ''
  if (['zip', 'rar', '7z', 'tar', 'gz', 'bz2'].includes(ext)) return 'archive'
  if (['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp'].includes(ext)) return 'picture'
  if (['mp4', 'mkv', 'mov', 'webm', 'avi'].includes(ext)) return 'video'
  if (['mp3', 'flac', 'wav', 'ogg', 'm4a'].includes(ext)) return 'audio'
  if (['txt', 'md', 'pdf', 'doc', 'docx'].includes(ext)) return 'doc'
  return 'file'
}
</script>

<template>
  <span class="file-icon" :class="`file-icon--${category(kind, mime, name)}`" aria-hidden="true">
    <!-- 目录 -->
    <svg v-if="category(kind, mime, name) === 'dir'" viewBox="0 0 24 24" fill="none">
      <path
        d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linejoin="round"
      />
    </svg>

    <!-- 图片 -->
    <svg v-else-if="category(kind, mime, name) === 'picture'" viewBox="0 0 24 24" fill="none">
      <rect
        x="3"
        y="4"
        width="18"
        height="16"
        rx="2"
        stroke="currentColor"
        stroke-width="1.6"
      />
      <circle cx="8.5" cy="9.5" r="1.6" fill="currentColor" />
      <path
        d="m4 17 5-5 4 4 3-3 4 4"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    </svg>

    <!-- 视频 -->
    <svg v-else-if="category(kind, mime, name) === 'video'" viewBox="0 0 24 24" fill="none">
      <rect
        x="3"
        y="5"
        width="18"
        height="14"
        rx="2"
        stroke="currentColor"
        stroke-width="1.6"
      />
      <path d="m10 9 5 3-5 3V9z" fill="currentColor" />
    </svg>

    <!-- 音频 -->
    <svg v-else-if="category(kind, mime, name) === 'audio'" viewBox="0 0 24 24" fill="none">
      <path
        d="M9 18V6l10-2v12"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
      <circle cx="6.5" cy="18" r="2.5" stroke="currentColor" stroke-width="1.6" />
      <circle cx="16.5" cy="16" r="2.5" stroke="currentColor" stroke-width="1.6" />
    </svg>

    <!-- 压缩包 -->
    <svg v-else-if="category(kind, mime, name) === 'archive'" viewBox="0 0 24 24" fill="none">
      <path
        d="M4 8a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8z"
        stroke="currentColor"
        stroke-width="1.6"
      />
      <path
        d="M10 3h4v3h-4zM11 10h2v2h-2zM11 14h2v2h-2z"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linejoin="round"
      />
    </svg>

    <!-- 文档 -->
    <svg v-else-if="category(kind, mime, name) === 'doc'" viewBox="0 0 24 24" fill="none">
      <path
        d="M6 3h8l4 4v14H6V3z"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linejoin="round"
      />
      <path
        d="M14 3v4h4M9 12h6M9 16h6"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linecap="round"
      />
    </svg>

    <!-- 通用文件 -->
    <svg v-else viewBox="0 0 24 24" fill="none">
      <path
        d="M6 3h8l4 4v14H6V3z"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linejoin="round"
      />
      <path d="M14 3v4h4" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" />
    </svg>
  </span>
</template>

<style scoped>
.file-icon {
  display: inline-flex;
  width: 16px;
  height: 16px;
  flex-shrink: 0;
}

.file-icon svg {
  width: 16px;
  height: 16px;
}

/* 目录用主色，文件用次级文字色 —— UI 设计 §3.4 */
.file-icon--dir {
  color: var(--color-primary);
}

.file-icon--picture,
.file-icon--video,
.file-icon--audio {
  color: var(--color-text-secondary);
}

.file-icon--doc,
.file-icon--archive,
.file-icon--file {
  color: var(--color-text-secondary);
}
</style>
