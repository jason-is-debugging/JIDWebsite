<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { onBeforeRouteLeave, useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import MarkdownEditor from '@/components/markdown/MarkdownEditor.vue'
import ArticleMetaForm from '@/components/admin/ArticleMetaForm.vue'
import ArticleConflictDialog from '@/components/admin/ArticleConflictDialog.vue'
import MarkdownImageUpload from '@/components/admin/MarkdownImageUpload.vue'
import VisibilityTag from '@/components/common/VisibilityTag.vue'
import { useArticleEditor } from '@/composables/useArticleEditor'
import { useBlogAdminStore } from '@/stores/blogAdmin'
import { useMediaQuery } from '@/composables/useMediaQuery'
import type { MarkdownEditorLayout } from '@/types/markdown'
import type { SaveState } from '@/composables/useArticleEditor'

/**
 * 后台文章编辑器页
 *
 * ⚠️ **新建与编辑是同一个组件** —— 靠路由参数区分。
 *
 * ⚠️ **自动保存与冲突逻辑全在 `useArticleEditor` 里** ——
 *    页面只管编排（元信息表单 + 编辑器 + 保存条 + 冲突框 + 离开确认）。
 *
 * ⚠️ **页面层不调 `markDirty()`** —— composable 自己 watch 正文与元信息，
 *    页面再调一次会重复计数。
 */

const route = useRoute()
const router = useRouter()
const blogAdminStore = useBlogAdminStore()

/** 移动端判定 */
const isMobile = useMediaQuery('(max-width: 767px)')

/**
 * 编辑器布局模式
 *
 * ⚠️ **局部 ref** —— 只有这一个页面用。
 *    移动端默认 `'write'`（需求 M-07 第 3 条）。
 */
const layout = ref<MarkdownEditorLayout>(isMobile.value ? 'write' : 'split')

const editor = useArticleEditor()

/** 是不是新建 */
const isNew = computed(() => route.name === 'admin-article-new')

/** 要编辑的文章 id */
const articleId = computed(() => {
  const raw = route.params.id
  const parsed = typeof raw === 'string' ? Number.parseInt(raw, 10) : NaN
  return Number.isInteger(parsed) ? parsed : null
})

/** 冲突对话框是否打开 */
const conflictVisible = ref(false)
/** 是否是「手动保存」触发的冲突 —— 只有这种情况才弹框 */
const conflictFromManualSave = ref(false)

/** 图片上传对话框 */
const imageUploadVisible = ref(false)

/** 移动端「文章设置」折叠条是否展开 */
const settingsExpanded = ref(false)

/** 打开图片上传 */
function openImageUpload(): void {
  imageUploadVisible.value = true
}

/**
 * 图片上传完成 —— 插入到正文末尾
 *
 * ⚠️ **插到末尾而不是光标处** —— 编辑器的 textarea 光标位置
 *    没有对外暴露接口（MarkdownEditor 的 `insert` 是内部方法）。
 *    插到末尾后用户可以自己拖动调整位置。
 */
function handleImageInserted(markdown: string): void {
  const current = editor.contentMd.value
  const separator = current === '' || current.endsWith('\n') ? '' : '\n'
  // ⚠️ **改 contentMd 会触发 composable 里的 watch** → 自动标记 dirty
  editor.contentMd.value = `${current}${separator}${markdown}\n`
}

/**
 * 保存状态的视觉规格 —— **图标 + 文字 + 颜色三重编码**
 *
 * ⚠️ **颜色不是唯一信息** —— 色觉障碍用户也要能读懂状态
 *    （设计基调 §八）。所以每态都配一个图标。
 *
 * ⚠️ **「有未保存的修改」用 `--color-private-on-light` 而不是 `--color-warning`** ——
 *    `--color-warning` #E6A23C 在白底上只有 **2.28:1**，远低于 4.5:1。
 *    关键状态反而最看不清是不可接受的。
 */
interface SaveStateVisual {
  text: string
  icon: string
  className: string
}

const SAVE_STATE_VISUAL: Record<SaveState, SaveStateVisual> = {
  idle: { text: '尚未保存', icon: 'Document', className: 'blog-editor__save-state--idle' },
  dirty: {
    text: '有未保存的修改',
    icon: 'EditPen',
    className: 'blog-editor__save-state--dirty',
  },
  saving: { text: '保存中…', icon: 'Loading', className: 'blog-editor__save-state--saving' },
  saved: { text: '已保存', icon: 'CircleCheck', className: 'blog-editor__save-state--saved' },
  conflict: {
    text: '有冲突，服务端版本更新',
    icon: 'WarningFilled',
    className: 'blog-editor__save-state--conflict',
  },
  error: {
    text: '保存失败',
    icon: 'CircleClose',
    className: 'blog-editor__save-state--error',
  },
}

/** 保存状态文案 */
const saveStateText = computed(() => {
  // ⚠️ **失败时显示后端给的具体原因** —— 只写「保存失败」没法排查
  if (editor.saveState.value === 'error' && editor.saveError.value !== '') {
    return editor.saveError.value
  }
  return SAVE_STATE_VISUAL[editor.saveState.value].text
})

/** 保存状态图标 */
const saveStateIcon = computed(() => SAVE_STATE_VISUAL[editor.saveState.value].icon)

/** 保存状态样式类 */
const saveStateClass = computed(() => SAVE_STATE_VISUAL[editor.saveState.value].className)

/**
 * 有未保存的修改（含正在保存中）
 *
 * ⚠️ **新建且一个字都没写时不拦** —— 空页面离开不烦人（需求 §3.1.4）。
 */
const hasUnsavedChanges = computed(
  () => editor.dirty.value || editor.saveState.value === 'saving',
)

/** 手动保存 */
async function handleSave(): Promise<void> {
  conflictFromManualSave.value = false
  await editor.saveManually()
}

/**
 * ⚠️ **自动保存冲突不弹框** —— 频繁保存会一直弹，打断写作。
 *    只有**手动保存**触发的冲突才弹对话框。
 */
watch(editor.conflicted, (value) => {
  if (!value) return
  if (!conflictFromManualSave.value) return
  conflictVisible.value = true
})

/** 「用我的覆盖」—— 把 revision 改成服务端最新值重发 */
async function handleOverwrite(): Promise<void> {
  conflictVisible.value = false
  await editor.overwriteWithMine()
  ElMessage.success('已用本地内容覆盖服务端版本')
}

/** 「载入最新」—— 丢弃本地内容，重新拉服务端版本 */
async function handleReload(): Promise<void> {
  conflictVisible.value = false
  await editor.reloadLatest()
  ElMessage.success('已载入最新版本')
}

/** 键盘快捷键 —— Ctrl/Cmd + S 手动保存 */
function onKeydown(e: KeyboardEvent): void {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
    // ⚠️ **必须 preventDefault** —— 否则会触发浏览器的「保存网页」
    e.preventDefault()
    void handleSave()
  }
}

/** 关闭标签页前的未保存确认 */
function handleBeforeUnload(e: BeforeUnloadEvent): void {
  if (!hasUnsavedChanges.value) return
  // ⚠️ 现代浏览器要求设置 returnValue 才能显示确认框
  e.preventDefault()
  e.returnValue = ''
}

onMounted(async () => {
  await blogAdminStore.ensureLoaded()
  if (!isNew.value && articleId.value !== null) {
    await editor.load(articleId.value)
  }
  window.addEventListener('keydown', onKeydown)
  window.addEventListener('beforeunload', handleBeforeUnload)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  window.removeEventListener('beforeunload', handleBeforeUnload)
})

/** 移动端路由离开确认 */
onBeforeRouteLeave(() => {
  if (!hasUnsavedChanges.value) return true
  return window.confirm('有未保存的修改，确定离开吗？')
})
</script>

<template>
  <div class="blog-editor">
    <!-- 加载中 -->
    <div v-if="editor.loading.value" class="blog-editor__loading">
      <el-skeleton :rows="8" animated />
    </div>

    <!-- 加载失败 -->
    <div v-else-if="editor.loadError.value !== ''" class="blog-editor__error">
      <p class="blog-editor__error-text">{{ editor.loadError.value }}</p>
      <el-button type="primary" @click="router.back()">返回</el-button>
    </div>

    <template v-else>
      <!--
        ⚠️ **保存条吸顶** —— 滚到正文底部时仍能看到「已保存 / 有未保存的修改」。
           这是写作场景里最需要常驻的一条信息。
      -->
      <header class="blog-editor__bar">
        <div class="blog-editor__bar-left">
          <el-button link @click="router.push({ name: 'admin-articles' })">← 返回列表</el-button>
          <span class="blog-editor__save-state" :class="saveStateClass">
            <el-icon class="blog-editor__save-state-icon">
              <component :is="saveStateIcon" />
            </el-icon>
            <span>{{ saveStateText }}</span>
          </span>
        </div>

        <div class="blog-editor__bar-right">
          <el-button :loading="editor.saveState.value === 'saving'" @click="handleSave">
            保存
          </el-button>
        </div>
      </header>

      <!-- 冲突提示条 —— 自动保存冲突时静默标记，不弹框 -->
      <el-alert
        v-if="editor.conflicted.value && !conflictVisible"
        type="warning"
        :closable="false"
        show-icon
        title="这篇文章在别处被修改过"
      >
        <template #default>
          <el-button link type="primary" @click="conflictVisible = true">处理冲突</el-button>
        </template>
      </el-alert>

      <!-- 封面异常提示 -->
      <el-alert
        v-if="editor.coverWarning.value !== null"
        type="warning"
        :closable="false"
        show-icon
        title="封面不可用"
      />

      <!--
        ⚠️ **移动端：元信息收进顶部可折叠「文章设置」条** ——
           移动端的核心任务是「写」，常驻展开的表单会把正文推到看不见的地方。
           折叠时显示当前值摘要 —— 管理员不看都知道现在是什么状态。
      -->
      <section v-if="isMobile" class="blog-editor__settings">
        <button
          type="button"
          class="blog-editor__settings-toggle"
          :aria-expanded="settingsExpanded"
          @click="settingsExpanded = !settingsExpanded"
        >
          <span class="blog-editor__settings-label">
            <el-icon><Menu /></el-icon>
            {{ settingsExpanded ? '收起文章设置' : '文章设置' }}
          </span>

          <!-- ⚠️ **可见性标记常驻** —— 发布前确认可见性是最容易出错的操作 -->
          <span class="blog-editor__settings-summary">
            <VisibilityTag :visibility="editor.form.value.visibility" />
          </span>
        </button>

        <div v-if="settingsExpanded" class="blog-editor__settings-body">
          <ArticleMetaForm
            :model="editor.form.value"
            :categories="blogAdminStore.categories"
            :tags="blogAdminStore.tags"
            @update:model="editor.form.value = $event"
            @submit="handleSave"
          />
        </div>
      </section>

      <div class="blog-editor__body">
        <!-- 元信息表单 —— 桌面端在左侧栏 -->
        <aside v-if="!isMobile" class="blog-editor__meta">
          <ArticleMetaForm
            :model="editor.form.value"
            :categories="blogAdminStore.categories"
            :tags="blogAdminStore.tags"
            @update:model="editor.form.value = $event"
            @submit="handleSave"
          />
        </aside>

        <!-- 编辑区 -->
        <main class="blog-editor__main">
          <!--
            ⚠️ **不用手动调 `markDirty()`** ——
               composable 自己 watch `contentMd` 与元信息，任一变化就标记。
               页面再调一次会**重复计数**（版本号跳 2），
               虽然不影响正确性，但会让「保存期间又改了」的判定更敏感。
          -->
          <MarkdownEditor
            v-model="editor.contentMd.value"
            v-model:layout="layout"
            :mobile="isMobile"
            :on-image-request="openImageUpload"
          />
        </main>
      </div>

      <!-- 冲突对话框 -->
      <ArticleConflictDialog
        v-model="conflictVisible"
        :current-revision="editor.conflictRevision.value"
        :expected-revision="editor.revision.value"
        @overwrite="handleOverwrite"
        @reload="handleReload"
      />

      <!-- 图片上传 -->
      <MarkdownImageUpload
        v-model="imageUploadVisible"
        @inserted="handleImageInserted"
      />
    </template>
  </div>
</template>

<style scoped>
.blog-editor {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-5) var(--space-6) var(--space-8);
}

.blog-editor__loading,
.blog-editor__error {
  padding: var(--space-5) 0;
}

.blog-editor__error {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-3);
}

.blog-editor__error-text {
  margin: 0;
  font-size: var(--font-size-body);
  color: var(--color-danger);
}

/* ⚠️ **保存条吸顶** —— 滚到底部仍能看到保存状态 */
.blog-editor__bar {
  position: sticky;
  top: var(--layout-admin-header-height);
  z-index: 40;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  padding-bottom: var(--space-3);
  border-bottom: 1px solid var(--color-border-lighter);
  background-color: var(--color-bg-base);
}

.blog-editor__bar-left,
.blog-editor__bar-right {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

/* ⚠️ **图标 + 文字 + 颜色三重编码** —— 颜色不是唯一信息 */
.blog-editor__save-state {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.blog-editor__save-state-icon {
  font-size: 14px;
}

/**
 * ⚠️ **「有未保存的修改」用 `--color-private-on-light`** ——
 *    `--color-warning` #E6A23C 在白底上只有 2.28:1，不达标。
 *    橙褐 #8A5A12 是 5.91:1。
 */
.blog-editor__save-state--dirty {
  color: var(--color-private-on-light);
}

.blog-editor__save-state--saved {
  color: var(--color-public-on-light);
}

.blog-editor__save-state--conflict,
.blog-editor__save-state--error {
  color: var(--color-danger);
}

/* ⚠️ **保存中用中性灰** —— 橙色是「有未保存的修改」独有的 */
.blog-editor__save-state--saving {
  color: var(--color-text-secondary);
}

.blog-editor__body {
  display: flex;
  gap: var(--space-5);
  align-items: flex-start;
}

.blog-editor__meta {
  flex-shrink: 0;
  width: 320px;
  padding: var(--space-4);
  border: 1px solid var(--color-border-lighter);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
}

.blog-editor__main {
  flex: 1;
  min-width: 0;
}

/* 移动端「文章设置」折叠条 */
.blog-editor__settings {
  border: 1px solid var(--color-border-light);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
  overflow: hidden;
}

.blog-editor__settings-toggle {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  width: 100%;
  min-height: 44px;
  padding: var(--space-3);
  border: none;
  background: none;
  color: var(--color-text-regular);
  font-size: var(--font-size-caption);
  text-align: left;
  cursor: pointer;
}

.blog-editor__settings-toggle:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: -2px;
}

.blog-editor__settings-label {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
}

.blog-editor__settings-summary {
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.blog-editor__settings-body {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-3);
  border-top: 1px solid var(--color-border-light);
}

@media (max-width: 1279px) {
  .blog-editor__meta {
    width: 300px;
  }
}

@media (max-width: 767px) {
  .blog-editor {
    padding: var(--space-4) var(--space-4) var(--space-6);
  }

  /* ⚠️ 移动端元信息在折叠条里，主体单列 */
  .blog-editor__body {
    flex-direction: column;
  }
}
</style>
