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
  createCategory,
  deleteCategory,
  getAdminCategories,
  getCategoryDeletePreview,
  updateCategory,
} from '@/api/blogAdmin'
import { useBlogAdminStore } from '@/stores/blogAdmin'
import type { CategoryAdmin, CategoryDeletePreview } from '@/types/blog'

/**
 * 后台分类管理页
 *
 * ⚠️ **管理页直接请求，不读 store** —— 管理页要做增删改，
 *    store 里的缓存会过期。改完后调 `refresh()` 同步 store。
 */

const blogAdminStore = useBlogAdminStore()

/** 分类列表 */
const items = ref<CategoryAdmin[]>([])
/** 加载中 */
const loading = ref(false)

/** 新建 / 编辑弹窗 */
const formVisible = ref(false)
/** 编辑对象。`null` = 新建 */
const formTarget = ref<CategoryAdmin | null>(null)
/** 提交中 */
const submitting = ref(false)
/** 字段级错误 */
const fieldError = ref<string | null>(null)

/** 删除对话框 */
const deleteVisible = ref(false)
/** 删除目标 */
const deleteTarget = ref<CategoryAdmin | null>(null)
/** 影响预检结果 */
const impact = ref<CategoryDeletePreview | null>(null)
/** 删除提交中 */
const deleting = ref(false)

/** 加载列表 */
async function loadList(): Promise<void> {
  loading.value = true
  try {
    items.value = await getAdminCategories()
  } catch (err) {
    ElMessage.error(err instanceof Error ? err.message : '分类列表加载失败')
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
  formTarget.value = item as CategoryAdmin
  fieldError.value = null
  formVisible.value = true
}

/**
 * 提交表单
 *
 * ⚠️ **名称冲突是字段级错误（40006）** —— 定位到 `name` 输入框，
 *    不弹全局提示。
 */
async function handleSubmit(payload: {
  name: string
  slug?: string
  description?: string | null
  sortOrder?: number
}): Promise<void> {
  submitting.value = true
  fieldError.value = null
  try {
    if (formTarget.value === null) {
      await createCategory(payload)
      ElMessage.success('分类已创建')
    } else {
      await updateCategory(formTarget.value.id, payload)
      ElMessage.success('分类已更新')
    }
    formVisible.value = false
    await loadList()
    // ⚠️ **刷新 store 里的字典** —— 别的页面在用
    await blogAdminStore.refresh()
  } catch (err) {
    // ⚠️ 40006 → 字段级错误
    const code = (err as { code?: number }).code
    if (code === 40006) {
      fieldError.value = err instanceof Error ? err.message : '分类名称已被占用'
    } else {
      ElMessage.error(err instanceof Error ? err.message : '保存失败')
    }
  } finally {
    submitting.value = false
  }
}

/**
 * 打开删除对话框 —— **先拉影响预检**
 *
 * ⚠️ **预检由页面发起**，不是组件 —— 组件只渲染后端给的 `options`。
 */
async function openDelete(item: TaxonomyItem): Promise<void> {
  const category = item as CategoryAdmin
  deleteTarget.value = category
  impact.value = null
  deleteVisible.value = true
  try {
    impact.value = await getCategoryDeletePreview(category.id)
  } catch (err) {
    ElMessage.error(err instanceof Error ? err.message : '影响预检失败')
  }
}

/**
 * 确认删除
 *
 * ⚠️ **策略按 kind 收窄** —— 分类页只接受分类策略。
 *    收到别的策略就是后端给了不该给的东西，**不能静默执行**。
 */
async function handleDelete(
  strategy: CategoryDeleteStrategy | TagDeleteStrategy,
  targetCategoryId?: number,
): Promise<void> {
  if (deleteTarget.value === null) return
  if (strategy !== 'migrate' && strategy !== 'uncategorize' && strategy !== 'delete_articles') {
    ElMessage.error('删除方式不合法')
    return
  }
  deleting.value = true
  try {
    const res = await deleteCategory(deleteTarget.value.id, { strategy, targetCategoryId })
    deleteVisible.value = false

    // ⚠️ **用响应的计数给准确提示**
    if (res.strategy === 'uncategorize') {
      ElMessage.success(`已删除分类，${res.affectedArticles} 篇文章已置为未分类`)
    } else if (res.strategy === 'migrate') {
      ElMessage.success(`已删除分类，${res.affectedArticles} 篇文章已迁移`)
    } else if (res.strategy === 'delete_articles') {
      ElMessage.warning(`已删除分类，${res.deletedArticles} 篇文章被一并删除`)
    } else {
      ElMessage.success('分类已删除')
    }

    await loadList()
    await blogAdminStore.refresh()
  } catch (err) {
    ElMessage.error(err instanceof Error ? err.message : '删除失败')
  } finally {
    deleting.value = false
  }
}

/**
 * 拖拽排序
 *
 * ⚠️ **按新顺序重排排序值** —— 后端的 `sort_order` 是整数，
 *    拖拽后按位置重新赋值。
 */
async function handleReorder(orderedIds: number[]): Promise<void> {
  const reordered = orderedIds
    .map((id) => items.value.find((c) => c.id === id))
    .filter((c): c is CategoryAdmin => c !== undefined)

  const previous = items.value
  items.value = reordered.map((c, index) => ({ ...c, sortOrder: index }))

  try {
    // ⚠️ **逐个更新** —— 后端没有批量排序接口
    for (const c of reordered) {
      await updateCategory(c.id, {
        name: c.name,
        slug: c.slug,
        description: c.description,
        sortOrder: c.sortOrder,
        coverNodeId: c.coverNodeId,
      })
    }
    ElMessage.success('排序已保存')
    await loadList()
  } catch (err) {
    items.value = previous
    ElMessage.error(err instanceof Error ? err.message : '排序保存失败')
  }
}

onMounted(loadList)
</script>

<template>
  <div class="category-admin">
    <header class="category-admin__header">
      <h1 class="category-admin__title">分类管理</h1>
      <el-button type="primary" @click="openCreate">新建分类</el-button>
    </header>

    <TaxonomyTable
      :items="items"
      kind="category"
      :loading="loading"
      sortable
      @edit="openEdit"
      @remove="openDelete"
      @reorder="handleReorder"
    />

    <!-- 新建 / 编辑 -->
    <TaxonomyFormDialog
      v-model="formVisible"
      kind="category"
      :initial="formTarget"
      :submitting="submitting"
      :field-error="fieldError"
      @submit="handleSubmit"
    />

    <!-- 删除影响提示 -->
    <TaxonomyDeleteDialog
      v-model="deleteVisible"
      kind="category"
      :impact="impact"
      :submitting="deleting"
      @confirm="handleDelete"
    />
  </div>
</template>

<style scoped>
.category-admin {
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
  padding: var(--space-5) var(--space-6) var(--space-8);
}

.category-admin__header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.category-admin__title {
  margin: 0;
  font-size: var(--font-size-h2);
  line-height: var(--line-height-h2);
  color: var(--color-text-primary);
}

@media (max-width: 767px) {
  .category-admin {
    padding: var(--space-4) var(--space-4) var(--space-6);
  }
}
</style>
