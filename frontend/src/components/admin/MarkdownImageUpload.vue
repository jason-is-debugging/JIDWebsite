<script setup lang="ts">
import { ref } from 'vue'
import { getAdminChildren, uploadDriveFile } from '@/api/driveAdmin'
import { DRIVE_ROOT_ID } from '@/utils/driveConstants'
import type { DriveNodeAdmin } from '@/types/drive'

/**
 * 图片上传对话框 —— 选目录 + 选文件 + 上传
 *
 * ⚠️ **上传逻辑不在 `MarkdownEditor` 里** —— 那个组件是通用的
 *    （阶段一就写好，四处复用）。上传是博客后台特有的（要选网盘目录），
 *    塞进去会让通用组件依赖网盘。页面注入回调。
 *
 * ⚠️ **插入的是相对路径** `/api/drive/files/{id}/content` ——
 *    不是完整 URL，换域名时内容不用改。
 */

const props = defineProps<{
  /** 是否显示 */
  modelValue: boolean
}>()

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  /**
   * 上传完成 —— 传出要插入的 Markdown
   *
   * ⚠️ 传的是**整行 Markdown**，不是裸地址 —— 页面直接拼到正文里。
   */
  inserted: [markdown: string]
}>()

/** 当前浏览的目录 id */
const currentDirId = ref<number>(DRIVE_ROOT_ID)
/** 目录内容 */
const nodes = ref<DriveNodeAdmin[]>([])
/** 加载中 */
const loading = ref(false)
/** 上传中 */
const uploading = ref(false)
/** 选中的文件 */
const selectedFile = ref<File | null>(null)
/** 上传后的提示 */
const uploadHint = ref('')

/** 允许的图片类型 */
const ACCEPT = 'image/png,image/jpeg,image/gif,image/webp,image/svg+xml'

/** 刷新当前目录 */
async function loadDir(dirId: number): Promise<void> {
  loading.value = true
  try {
    const res = await getAdminChildren(dirId)
    nodes.value = res.items
  } catch {
    nodes.value = []
  } finally {
    loading.value = false
  }
}

/** 打开时加载根目录 */
async function handleOpen(): Promise<void> {
  currentDirId.value = DRIVE_ROOT_ID
  selectedFile.value = null
  uploadHint.value = ''
  await loadDir(DRIVE_ROOT_ID)
}

/** 进入子目录 */
function enterDir(node: DriveNodeAdmin): void {
  currentDirId.value = node.id
  void loadDir(node.id)
}

/** 选文件 */
function onFileChange(event: Event): void {
  const target = event.target as HTMLInputElement
  selectedFile.value = target.files?.[0] ?? null
  uploadHint.value = ''
}

/** 上传 */
async function handleUpload(): Promise<void> {
  if (selectedFile.value === null) return
  uploading.value = true
  uploadHint.value = ''
  try {
    const node = await uploadDriveFile(currentDirId.value, selectedFile.value)
    // ⚠️ **插入相对路径** —— 换域名时内容不用改
    const url = `/api/drive/files/${node.id}/content`
    emit('inserted', `![${node.name}](${url})`)
    emit('update:modelValue', false)
  } catch (err) {
    uploadHint.value = err instanceof Error ? err.message : '上传失败'
  } finally {
    uploading.value = false
  }
}
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    title="上传图片到网盘"
    width="560px"
    @open="handleOpen"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <!-- 目标目录 -->
    <div class="markdown-image-upload__dir">
      <span class="markdown-image-upload__dir-label">上传到</span>
      <el-button link type="primary" size="small" @click="loadDir(DRIVE_ROOT_ID)">
        根目录
      </el-button>
      <span class="markdown-image-upload__dir-id">节点 #{{ currentDirId }}</span>
    </div>

    <!-- 目录内容 -->
    <div v-loading="loading" class="markdown-image-upload__nodes">
      <p v-if="nodes.length === 0 && !loading" class="markdown-image-upload__empty">
        这个目录是空的
      </p>
      <button
        v-for="node in nodes"
        :key="node.id"
        type="button"
        class="markdown-image-upload__node"
        @click="node.kind === 'dir' ? enterDir(node) : undefined"
      >
        <el-icon><component :is="node.kind === 'dir' ? 'Folder' : 'Picture'" /></el-icon>
        <span class="markdown-image-upload__node-name">{{ node.name }}</span>
      </button>
    </div>

    <!-- 选文件 -->
    <div class="markdown-image-upload__file">
      <input
        type="file"
        :accept="ACCEPT"
        class="markdown-image-upload__file-input"
        @change="onFileChange"
      />
      <span v-if="selectedFile !== null" class="markdown-image-upload__file-name">
        {{ selectedFile.name }}
      </span>
      <span v-else class="markdown-image-upload__file-hint">选择一张图片</span>
    </div>

    <!-- ⚠️ **上传后要提示可见性** —— 传到私有目录的话访客看不到 -->
    <el-alert
      v-if="uploadHint !== ''"
      type="error"
      :closable="false"
      show-icon
      :title="uploadHint"
    />

    <template #footer>
      <el-button @click="emit('update:modelValue', false)">取消</el-button>
      <el-button type="primary" :loading="uploading" :disabled="selectedFile === null" @click="handleUpload">
        上传并插入
      </el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.markdown-image-upload__dir {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-bottom: var(--space-3);
}

.markdown-image-upload__dir-label {
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.markdown-image-upload__dir-id {
  font-size: var(--font-size-micro);
  color: var(--color-text-placeholder);
}

.markdown-image-upload__nodes {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  max-height: 200px;
  overflow-y: auto;
  padding: var(--space-2);
  border: 1px solid var(--color-border-lighter);
  border-radius: var(--radius-sm);
}

.markdown-image-upload__node {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-2);
  border: none;
  border-radius: var(--radius-sm);
  background: none;
  color: var(--color-text-regular);
  font-size: var(--font-size-caption);
  text-align: left;
  cursor: pointer;
}

.markdown-image-upload__node:hover {
  background-color: var(--color-bg-subtle);
}

.markdown-image-upload__node:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

.markdown-image-upload__node-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.markdown-image-upload__empty {
  margin: 0;
  padding: var(--space-3);
  font-size: var(--font-size-micro);
  color: var(--color-text-placeholder);
  text-align: center;
}

.markdown-image-upload__file {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-top: var(--space-3);
}

.markdown-image-upload__file-name {
  font-size: var(--font-size-caption);
  color: var(--color-text-regular);
}

.markdown-image-upload__file-hint {
  font-size: var(--font-size-caption);
  color: var(--color-text-placeholder);
}
</style>
