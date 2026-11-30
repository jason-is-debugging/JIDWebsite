<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { ElMessage } from 'element-plus'
import TaxonomyTable, { type TaxonomyItem } from '@/components/admin/TaxonomyTable.vue'
import TaxonomyFormDialog from '@/components/admin/TaxonomyFormDialog.vue'
import TaxonomyDeleteDialog, {
  type CategoryDeleteStrategy,
  type TagDeleteStrategy,
} from '@/components/admin/TaxonomyDeleteDialog.vue'
import {
  createTag,
  deleteTag,
  getAdminTags,
  getTagDeletePreview,
  updateTag,
} from '@/api/blogAdmin'
import { useBlogAdminStore } from '@/stores/blogAdmin'
import type { TagAdmin, TagDeletePreview } from '@/types/blog'
import type { TagColor } from '@/types/enums'

/**
 * 后台标签管理页
 *
 * ⚠️ **同名标签只是警告，不是错误**（契约 B-42）——
 *    创建成功后要把 `warnings` 显示出来，**允许用户继续**。
 */

const blogAdminStore = useBlogAdminStore()

/** 标签列表 */
const items = ref<TagAdmin[]>([])
/** 加载中 */
const loading = ref(false)

/** 新建 / 编辑弹窗 */
const formVisible = ref(false)
/** 编辑对象。`null` = 新建 */
const formTarget = ref<TagAdmin | null>(null)
/** 提交中 */
const submitting = ref(false)
/** 字段级错误 */
const fieldError = ref<string | null>(null)

/** 删除对话框 */
const deleteVisible = ref(false)
/** 删除目标 */
const deleteTarget = ref<TagAdmin | null>(null)
/** 影响预检结果 */
const impact = ref<TagDeletePreview | null>(null)
/** 删除提交中 */
const deleting = ref(false)

/** 加载列表 */
async function loadList(): Promise<void> {
  loading.value = true
  try {
    items.value = await getAdminTags()
  } catch (err) {
    ElMessage.error(err instanceof Error ? err.message : '标签列表加载失败')
  } finally {
    loading.value = false
  }
}

/** 打开新建 */
function openCreate(): void {
  formTarget.value = null
  fieldError.value = null
  formVisible.value = true
}

/** 打开编辑 */
function openEdit(item: TaxonomyItem): void {
  formTarget.value = item as TagAdmin
  fieldError.value = null
  formVisible.value = true
}

/** 提交表单 */
async function handleSubmit(payload: {
  name: string
  slug?: string
  color?: TagColor
}): Promise<void> {
  submitting.value = true
  fieldError.value = null
  try {
    if (formTarget.value === null) {
      const res = await createTag(payload)
      ElMessage.success('标签已创建')
      // ⚠️ **同名标签 → warning 通道** —— 不阻断，但要告知
      if (res.warnings.length > 0) {
        ElMessage.warning(res.warnings.join('；'))
      }
    } else {
      await updateTag(formTarget.value.id, payload)
      ElMessage.success('标签已更新')
    }
    formVisible.value = false
    await loadList()
    await blogAdminStore.refresh()
  } catch (err) {
    const code = (err as { code?: number }).code
    if (code === 40006) {
      fieldError.value = err instanceof Error ? err.message : '标签名称已被占用'
    } else {
      ElMessage.error(err instanceof Error ? err.message : '保存失败')
    }
  } finally {
    submitting.value = false
  }
}

/** 打开删除对话框 —— 先拉影响预检 */
async function openDelete(item: TaxonomyItem): Promise<void> {
  const tag = item as TagAdmin
  deleteTarget.value = tag
  impact.value = null
  deleteVisible.value = true
  try {
    impact.value = await getTagDeletePreview(tag.id)
  } catch (err) {
    ElMessage.error(err instanceof Error ? err.message : '影响预检失败')
  }
}

/**
 * 确认删除
 *
 * ⚠️ **策略按 kind 收窄** —— 标签页只接受 `unbind` / `delete_articles`。
 */
async function handleDelete(strategy: CategoryDeleteStrategy | TagDeleteStrategy): Promise<void> {
  if (deleteTarget.value === null) return
  if (strategy !== 'unbind' && strategy !== 'delete_articles') {
    ElMessage.error('删除方式不合法')
    return
  }
  deleting.value = true
  try {
    const res = await deleteTag(deleteTarget.value.id, { strategy })
    deleteVisible.value = false

    if (res.strategy === 'unbind') {
      ElMessage.success(`已删除标签，${res.unboundArticles} 篇文章已解除关联`)
    } else {
      ElMessage.warning(`已删除标签，${res.deletedArticles} 篇文章被一并删除`)
    }

    await loadList()
    await blogAdminStore.refresh()
  } catch (err) {
    ElMessage.error(err instanceof Error ? err.message : '删除失败')
  } finally {
    deleting.value = false
  }
}

onMounted(loadList)
</script>

<template>
  <div class="tag-admin">
    <header class="tag-admin__header">
      <h1 class="tag-admin__title">标签管理</h1>
      <el-button type="primary" @click="openCreate">新建标签</el-button>
    </header>

    <TaxonomyTable
      :items="items"
      kind="tag"
      :loading="loading"
      @edit="openEdit"
      @remove="openDelete"
    />

    <!-- 新建 / 编辑 -->
    <TaxonomyFormDialog
      v-model="formVisible"
      kind="tag"
      :initial="formTarget"
      :submitting="submitting"
      :field-error="fieldError"
      @submit="handleSubmit"
    />

    <!-- 删除影响提示 -->
    <TaxonomyDeleteDialog
      v-model="deleteVisible"
      kind="tag"
      :impact="impact"
      :submitting="deleting"
      @confirm="handleDelete"
    />
  </div>
</template>

<style scoped>
.tag-admin {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  padding: var(--space-5) var(--space-6) var(--space-8);
}

.tag-admin__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.tag-admin__title {
  margin: 0;
  font-size: var(--font-size-h2);
  line-height: var(--line-height-h2);
  color: var(--color-text-primary);
}

@media (max-width: 767px) {
  .tag-admin {
    padding: var(--space-4) var(--space-4) var(--space-6);
  }
}
</style>
