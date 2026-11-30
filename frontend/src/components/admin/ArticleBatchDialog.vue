<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { BATCH_ARTICLE_LIMIT } from '@/utils/blogConstants'
import type { BatchArticleRequest } from '@/types/blog'
import type { CategoryAdmin, TagAdmin } from '@/types/blog'
import type { Visibility } from '@/types/enums'

/**
 * 批量操作对话框 —— 删除 / 改可见性 / 改分类 / 改标签
 *
 * ⚠️ **部分失败要明确告知** —— 后端是「部分失败」语义，
 *    失败的条目不在 `succeeded` 里，要单独报出来（契约 B-57）。
 *
 * ⚠️ **超过 100 篇禁用提交** —— 前端预防为主，后端 40008 兜底。
 */

/** 批量操作的上限 —— 与后端一致 */
const BATCH_LIMIT = BATCH_ARTICLE_LIMIT

/** 四种动作 */
const ACTIONS: { value: BatchArticleRequest['action']; label: string }[] = [
  { value: 'delete', label: '删除' },
  { value: 'set_visibility', label: '修改可见性' },
  { value: 'set_category', label: '修改分类' },
  { value: 'set_tags', label: '修改标签' },
]

const props = withDefaults(
  defineProps<{
    /** 是否显示 */
    modelValue: boolean
    /** 已选文章数 */
    count: number
    /**
     * 已选文章 id
     *
     * ⚠️ **必须传** —— 提交时要带上具体是哪几篇。
     *    只传 count 的话组件没法组装请求体。
     */
    articleIds: number[]
    /** 分类字典 */
    categories: CategoryAdmin[]
    /** 标签字典 */
    tags: TagAdmin[]
    /** 提交中 */
    submitting?: boolean
  }>(),
  {
    submitting: false,
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  /** 提交 */
  submit: [payload: BatchArticleRequest]
}>()

/** 当前动作 */
const action = ref<BatchArticleRequest['action']>('set_visibility')
/** 目标可见性 */
const visibility = ref<Visibility>('public')
/** 目标分类 id。`null` = 移出分类 */
const categoryId = ref<number | null>(null)
/** 目标标签 id */
const tagIds = ref<number[]>([])

/** 关闭时重置状态 */
watch(
  () => props.modelValue,
  (open) => {
    if (open) return
    action.value = 'set_visibility'
    visibility.value = 'public'
    categoryId.value = null
    tagIds.value = []
  },
)

/** 超限 —— 禁用提交 */
const overLimit = computed(() => props.count > BATCH_LIMIT)

/** 当前动作是否需要额外参数 */
const needsVisibility = computed(() => action.value === 'set_visibility')
const needsCategory = computed(() => action.value === 'set_category')
const needsTags = computed(() => action.value === 'set_tags')

/** 是否可以提交 */
const canSubmit = computed(() => {
  if (props.count === 0) return false
  if (overLimit.value) return false
  if (needsCategory.value && categoryId.value === null) {
    // 分类可以选「未分类」—— 那就是 null，所以这里不拦
    return true
  }
  return true
})

function onActionChange(value: string | number | boolean | undefined): void {
  if (value === 'delete' || value === 'set_visibility' || value === 'set_category' || value === 'set_tags') {
    action.value = value
  }
}

function onVisibilityChange(value: string | number | boolean | undefined): void {
  if (value === 'public' || value === 'private' || value === 'draft') {
    visibility.value = value
  }
}

function handleSubmit(): void {
  const payload: BatchArticleRequest = {
    articleIds: props.articleIds,
    action: action.value,
  }
  if (needsVisibility.value) payload.visibility = visibility.value
  if (needsCategory.value) payload.categoryId = categoryId.value
  if (needsTags.value) payload.tagIds = tagIds.value
  emit('submit', payload)
}
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    title="批量操作"
    width="480px"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <p class="article-batch__summary">已选 {{ count }} 篇文章</p>

    <!-- ⚠️ 超限时明确提示 —— 不静默截断 -->
    <el-alert
      v-if="overLimit"
      type="error"
      :closable="false"
      show-icon
      :title="`一次最多操作 ${BATCH_LIMIT} 篇，当前已选 ${count} 篇`"
    />

    <el-form label-width="72px" class="article-batch__form">
      <el-form-item label="操作">
        <el-radio-group :model-value="action" @update:model-value="onActionChange">
          <el-radio v-for="a in ACTIONS" :key="a.value" :value="a.value">{{ a.label }}</el-radio>
        </el-radio-group>
      </el-form-item>

      <el-form-item v-if="needsVisibility" label="可见性">
        <el-radio-group :model-value="visibility" @update:model-value="onVisibilityChange">
          <el-radio value="public">公开</el-radio>
          <el-radio value="private">私有</el-radio>
          <el-radio value="draft">草稿</el-radio>
        </el-radio-group>
      </el-form-item>

      <el-form-item v-if="needsCategory" label="分类">
        <el-select v-model="categoryId" placeholder="选择分类" clearable class="article-batch__select">
          <el-option :value="null" label="未分类" />
          <el-option
            v-for="c in categories"
            :key="c.id"
            :value="c.id"
            :label="`${c.name}（${c.articleCountAll ?? 0} 篇）`"
          />
        </el-select>
      </el-form-item>

      <el-form-item v-if="needsTags" label="标签">
        <el-select v-model="tagIds" multiple placeholder="选择标签（留空 = 清空标签）" class="article-batch__select">
          <el-option v-for="t in tags" :key="t.id" :value="t.id" :label="t.name" />
        </el-select>
      </el-form-item>
    </el-form>

    <template #footer>
      <el-button @click="emit('update:modelValue', false)">取消</el-button>
      <el-button
        type="primary"
        :loading="submitting"
        :disabled="!canSubmit"
        @click="handleSubmit"
      >
        确定
      </el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.article-batch__summary {
  margin: 0 0 var(--space-3);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.article-batch__form {
  margin-top: var(--space-3);
}

.article-batch__select {
  width: 100%;
}
</style>
