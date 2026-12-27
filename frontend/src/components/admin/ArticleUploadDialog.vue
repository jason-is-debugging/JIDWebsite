<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ElMessage, type UploadFile } from 'element-plus'
import MarkdownView from '@/components/markdown/MarkdownView.vue'
import { useDialogWidth } from '@/composables/useDialogWidth'
import { useMediaQuery } from '@/composables/useMediaQuery'
import { commitUploadedArticle, parseUploadedMarkdown } from '@/api/phaseFour'
import type {
  ArticleUploadParsePayload,
  SlugConflictStrategy,
  TaxonomyMissingStrategy,
} from '@/types/phaseFour'
import type { Visibility } from '@/types/enums'

/**
 * 本地 Markdown 推送确认页（P-01..P-07）
 *
 * ⚠️ 上传只解析不入库，管理员显式确认后才提交。
 * ⚠️ 同 slug 冲突策略必须显式选择，不默认覆盖。
 * ⚠️ 失败时保留已填字段与原文，不丢失用户调整。
 */

const props = defineProps<{
  modelValue: boolean
  categories: { id: number; name: string }[]
  tags: { id: number; name: string }[]
}>()

const emit = defineEmits<{
  'update:modelValue': [boolean]
  committed: [articleId: number]
}>()

const isMobile = useMediaQuery('(max-width: 767px)')
const dialogWidth = useDialogWidth('960px')

const file = ref<File | null>(null)
const draft = ref<ArticleUploadParsePayload | null>(null)
const parsing = ref(false)
const committing = ref(false)
const errorMessage = ref<string | null>(null)
const showRaw = ref(false)

const title = ref('')
const slug = ref('')
const publishedAt = ref('')
const categoryName = ref('')
const tagNames = ref<string[]>([])
const summary = ref('')
const visibility = ref<Visibility>('draft')
const conflictStrategy = ref<SlugConflictStrategy | ''>('')
const createMissingTaxonomy = ref(false)

const hasConflict = computed(() => draft.value?.conflict !== null && draft.value?.conflict !== undefined)

/** 关闭时重置所有状态，避免下次打开残留上一次的文件 */
function reset(): void {
  file.value = null
  draft.value = null
  parsing.value = false
  committing.value = false
  errorMessage.value = null
  showRaw.value = false
  title.value = ''
  slug.value = ''
  publishedAt.value = ''
  categoryName.value = ''
  tagNames.value = []
  summary.value = ''
  visibility.value = 'draft'
  conflictStrategy.value = ''
  createMissingTaxonomy.value = false
}

function close(): void {
  emit('update:modelValue', false)
}

watch(
  () => props.modelValue,
  (open) => {
    if (!open) reset()
  },
)

/** 按名称匹配已有分类 / 标签，得到后端需要的 ID；匹配不到则按选项决定是否新建 */
function matchedCategoryId(): number | null {
  const name = categoryName.value.trim()
  if (name === '') return null
  return props.categories.find((c) => c.name === name)?.id ?? null
}

function matchedTaxonomy(): { tagIds: number[]; tagNames: string[] } {
  if (!createMissingTaxonomy.value) {
    return {
      tagIds: tagNames.value
        .map((name) => props.tags.find((t) => t.name === name)?.id)
        .filter((id): id is number => typeof id === 'number'),
      tagNames: [],
    }
  }
  const tagIds: number[] = []
  const missingNames: string[] = []
  for (const name of tagNames.value) {
    const existing = props.tags.find((t) => t.name === name)
    if (existing) tagIds.push(existing.id)
    else missingNames.push(name)
  }
  return { tagIds, tagNames: missingNames }
}

/** 把解析结果填入可编辑表单 */
function applyDraft(parsed: ArticleUploadParsePayload): void {
  draft.value = parsed
  title.value = parsed.title
  slug.value = parsed.slug ?? ''
  publishedAt.value = parsed.publishedAt ?? ''
  categoryName.value = parsed.categoryName ?? parsed.category ?? ''
  tagNames.value = [...(parsed.tagNames.length > 0 ? parsed.tagNames : parsed.tags)]
  summary.value = parsed.summary
  visibility.value = parsed.visibility
  conflictStrategy.value = parsed.conflict ? '' : 'error'
  createMissingTaxonomy.value = false
  showRaw.value = false
}

async function onFileChange(uploadFile: UploadFile): Promise<void> {
  const raw = uploadFile.raw
  if (!raw) return
  if (!raw.name.toLowerCase().endsWith('.md')) {
    errorMessage.value = '请选择 .md 文件'
    return
  }
  file.value = raw
  errorMessage.value = null
  parsing.value = true
  try {
    applyDraft(await parseUploadedMarkdown(raw))
  } catch {
    // ⚠️ 解析失败不清掉已选文件，方便管理员换文件或重试
    errorMessage.value = '文件解析失败，请确认文件为 UTF-8 编码的 .md 文件'
  } finally {
    parsing.value = false
  }
}

/** 提交前校验 —— 冲突策略由管理员显式选择 */
function canSubmit(): boolean {
  if (!draft.value || title.value.trim() === '') return false
  return !hasConflict.value || conflictStrategy.value !== ''
}

async function handleCommit(): Promise<void> {
  if (!draft.value || !canSubmit()) return
  committing.value = true
  errorMessage.value = null
  const { tagIds, tagNames: newTagNames } = matchedTaxonomy()
  const taxonomyMissing: TaxonomyMissingStrategy = createMissingTaxonomy.value ? 'create' : 'skip'
  try {
    const res = await commitUploadedArticle({
      filename: draft.value.filename,
      title: title.value.trim(),
      slug: slug.value.trim() === '' ? null : slug.value.trim(),
      publishedAt: publishedAt.value.trim() === '' ? null : publishedAt.value.trim(),
      categoryId: matchedCategoryId(),
      categoryName: categoryName.value.trim() === '' ? null : categoryName.value.trim(),
      tagIds,
      tagNames: newTagNames,
      visibility: visibility.value,
      summary: summary.value,
      coverNodeId: draft.value.coverNodeId,
      coverUrl: draft.value.cover,
      contentMd: draft.value.contentMd,
      originalMd: draft.value.originalMd,
      conflictStrategy: (conflictStrategy.value || 'error') as SlugConflictStrategy,
      taxonomyMissing,
    })
    ElMessage.success(res.overwritten ? '已覆盖原有文章' : '文章已入库')
    emit('committed', res.articleId)
    close()
  } catch {
    // ⚠️ 失败保留确认页内容与原文，便于修改后重试
    errorMessage.value = '入库失败，请检查冲突策略与填写内容后重试'
  } finally {
    committing.value = false
  }
}
</script>

<template>
  <el-drawer
    :model-value="modelValue"
    title="从文件发布"
    :size="isMobile ? '100%' : dialogWidth"
    :close-on-click-modal="!committing"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <div class="article-upload">
      <el-upload
        class="article-upload__picker"
        :show-file-list="false"
        :auto-upload="false"
        accept=".md,text/markdown"
        :disabled="parsing || committing"
        @change="(f: UploadFile) => onFileChange(f)"
      >
        <el-button type="primary" :loading="parsing">
          {{ file ? '重新选择 .md 文件' : '选择 .md 文件' }}
        </el-button>
      </el-upload>

      <p v-if="file" class="article-upload__file">已选择：{{ file.name }}</p>
      <p v-if="errorMessage" class="article-upload__error" role="alert">{{ errorMessage }}</p>

      <div v-if="parsing" class="article-upload__hint">正在解析文件…</div>

      <template v-else-if="draft">
        <div class="article-upload__form">
          <label class="article-upload__field">
            <span>标题</span>
            <el-input v-model="title" maxlength="200" />
          </label>
          <label class="article-upload__field">
            <span>别名（slug）</span>
            <el-input v-model="slug" />
          </label>
          <label class="article-upload__field">
            <span>发布时间（ISO 8601）</span>
            <el-input v-model="publishedAt" placeholder="留空则使用当前时间" />
          </label>
          <label class="article-upload__field">
            <span>分类</span>
            <el-select v-model="categoryName" clearable allow-create filterable placeholder="未分类">
              <el-option v-for="c in categories" :key="c.id" :value="c.name" :label="c.name" />
            </el-select>
          </label>
          <label class="article-upload__field">
            <span>标签</span>
            <el-select v-model="tagNames" multiple clearable allow-create filterable placeholder="选择或输入标签">
              <el-option v-for="t in tags" :key="t.id" :value="t.name" :label="t.name" />
            </el-select>
          </label>
          <label class="article-upload__field">
            <span>摘要</span>
            <el-input v-model="summary" type="textarea" :rows="2" />
          </label>
          <label class="article-upload__field">
            <span>可见性</span>
            <el-radio-group v-model="visibility">
              <el-radio value="draft">草稿</el-radio>
              <el-radio value="public">公开</el-radio>
              <el-radio value="private">私有</el-radio>
            </el-radio-group>
          </label>

          <div v-if="hasConflict && draft.conflict" class="article-upload__field">
            <span>同 slug 冲突策略（冲突文章：{{ draft.conflict.title }}）</span>
            <el-radio-group v-model="conflictStrategy">
              <el-radio value="overwrite">覆盖（保留原 ID）</el-radio>
              <el-radio value="create_new">存为新文章</el-radio>
              <el-radio value="error">报错，不入库</el-radio>
            </el-radio-group>
          </div>

          <label class="article-upload__check">
            <el-checkbox v-model="createMissingTaxonomy" />
            <span>分类 / 标签匹配不到时自动新建</span>
          </label>
        </div>

        <div class="article-upload__content">
          <div class="article-upload__content-head">
            <strong>正文预览</strong>
            <el-button size="small" @click="showRaw = !showRaw">
              {{ showRaw ? '返回渲染预览' : '查看原文' }}
            </el-button>
          </div>
          <div class="article-upload__content-body">
            <pre v-if="showRaw" class="article-upload__raw">{{ draft.originalMd || draft.contentMd }}</pre>
            <MarkdownView v-else :source="draft.contentMd" />
          </div>
        </div>
      </template>
    </div>

    <template #footer>
      <div class="article-upload__footer">
        <el-button :disabled="committing" @click="close">取消</el-button>
        <el-button type="primary" :loading="committing" :disabled="!canSubmit()" @click="handleCommit">
          确认入库
        </el-button>
      </div>
    </template>
  </el-drawer>
</template>

<style scoped>
.article-upload {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.article-upload__file,
.article-upload__hint,
.article-upload__error {
  margin: 0;
  font-size: var(--font-size-caption);
}

.article-upload__error {
  color: var(--color-danger);
}

.article-upload__hint {
  color: var(--color-text-secondary);
}

.article-upload__form {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-3);
}

.article-upload__field {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  font-size: var(--font-size-caption);
  color: var(--color-text-regular);
}

.article-upload__check {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  grid-column: 1 / -1;
  font-size: var(--font-size-caption);
  color: var(--color-text-regular);
}

.article-upload__content {
  border: 1px solid var(--color-border-light);
  border-radius: var(--radius-md);
  overflow: hidden;
}

.article-upload__content-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: var(--space-2) var(--space-3);
  background-color: var(--color-bg-subtle);
  font-size: var(--font-size-caption);
}

.article-upload__content-body {
  max-height: 45vh;
  overflow: auto;
  padding: var(--space-4);
}

.article-upload__raw {
  margin: 0;
  white-space: pre-wrap;
  word-break: break-word;
  font-size: var(--font-size-caption);
  color: var(--color-text-primary);
}

.article-upload__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-2);
}

@media (max-width: 767px) {
  .article-upload__form {
    grid-template-columns: minmax(0, 1fr);
  }
}
</style>
