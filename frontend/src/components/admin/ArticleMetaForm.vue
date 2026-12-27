<script setup lang="ts">
import CoverPicker from '@/components/admin/CoverPicker.vue'
import type { ArticleFormModel } from '@/composables/useArticleEditor'
import type { CategoryAdmin, TagAdmin } from '@/types/blog'
import type { Visibility } from '@/types/enums'

/**
 * 元信息表单 —— 标题 / slug / 摘要 / 封面 / 分类 / 标签 / 可见性 / 置顶
 *
 * ⚠️ **不自己保存** —— emit 出去由页面调 api。
 *
 * ⚠️ **字段清单来自契约的请求体表** —— 后端要什么就显示什么。
 *
 * ⚠️ **表单里没有「保存」按钮** —— 页面顶部的保存条已有。
 *    两个保存入口会让人困惑「哪个才是真的」。
 */

const props = defineProps<{
  /** 表单模型 */
  model: ArticleFormModel
  /** 分类字典 */
  categories: CategoryAdmin[]
  /** 标签字典 */
  tags: TagAdmin[]
  /** 字段级错误 —— 后端返回的 `errors[]` */
  fieldError?: string | null
}>()

const emit = defineEmits<{
  /** 表单变化 */
  'update:model': [model: ArticleFormModel]
  /** 提交 */
  submit: []
}>()

/**
 * 可见性选项
 *
 * ⚠️ **图标与 `VisibilityTag` 同一套** —— `View` 公开 / `Lock` 私有 /
 *    `EditPen` 草稿。草稿用半铅笔是「未完成」的视觉隐喻，
 *    也不能用 `Document`（和「普通文章」没区别）。
 */
const VISIBILITY_OPTIONS: { value: Visibility; label: string; icon: string }[] = [
  { value: 'public', label: '公开', icon: 'View' },
  { value: 'private', label: '私有', icon: 'Lock' },
  { value: 'draft', label: '草稿', icon: 'EditPen' },
]

/**
 * 改一个字段
 *
 * ⚠️ **每次改动都 emit 整个新对象** —— 不改原对象（Vue 的响应式追踪
 *    依赖「换了引用」）。
 */
function patch(changes: Partial<ArticleFormModel>): void {
  emit('update:model', { ...props.model, ...changes })
}

function onVisibilityChange(value: string | number | boolean | undefined): void {
  if (value === 'public' || value === 'private' || value === 'draft') {
    patch({ visibility: value })
  }
}
</script>

<template>
  <el-form class="article-meta-form" label-width="72px" @submit.prevent="emit('submit')">
    <el-form-item label="标题" required :error="fieldError ?? undefined">
      <el-input
        :model-value="model.title"
        placeholder="文章标题"
        maxlength="200"
        @update:model-value="(v: string) => patch({ title: v })"
      />
    </el-form-item>

    <el-form-item label="别名">
      <!--
        ⚠️ **留空 = 服务端自动生成** —— 不在前端校验 slug 格式（后端做）。
        ⚠️ **提示要写清**：手填的 slug 会直接变成 URL。
      -->
      <el-input
        :model-value="model.slug"
        placeholder="留空自动生成（如 my-first-post）"
        @update:model-value="(v: string) => patch({ slug: v })"
      />
    </el-form-item>

    <el-form-item label="摘要">
      <el-input
        :model-value="model.summary"
        type="textarea"
        :rows="2"
        placeholder="留空自动截取正文前 150 字"
        @update:model-value="(v: string) => patch({ summary: v })"
      />
    </el-form-item>

    <el-form-item label="封面">
      <CoverPicker
        :node-id="model.coverNodeId"
        :url="model.coverUrl"
        @update:node-id="(v) => patch({ coverNodeId: v })"
        @update:url="(v) => patch({ coverUrl: v })"
      />
    </el-form-item>

    <el-form-item label="分类">
      <el-select
        :model-value="model.categoryId"
        placeholder="未分类"
        clearable
        class="article-meta-form__control"
        @update:model-value="(v: number | null | undefined) => patch({ categoryId: v ?? null })"
      >
        <el-option
          v-for="c in categories"
          :key="c.id"
          :value="c.id"
          :label="c.name"
        />
      </el-select>
    </el-form-item>

    <el-form-item label="标签">
      <el-select
        :model-value="model.tagIds"
        multiple
        placeholder="选择标签"
        class="article-meta-form__control"
        @update:model-value="(v: number[]) => patch({ tagIds: v })"
      >
        <el-option v-for="t in tags" :key="t.id" :value="t.id" :label="t.name" />
      </el-select>
    </el-form-item>

    <el-form-item label="可见性">
      <!--
        ⚠️ **每个选项带图标** —— 与表格里的 `VisibilityTag` 同一套图标，
           形成全站一致性。光看「公开/私有/草稿」三个词不够快。
      -->
      <el-radio-group
        :model-value="model.visibility"
        @update:model-value="onVisibilityChange"
      >
        <el-radio-button v-for="o in VISIBILITY_OPTIONS" :key="o.value" :value="o.value">
          <el-icon class="article-meta-form__visibility-icon">
            <component :is="o.icon" />
          </el-icon>
          {{ o.label }}
        </el-radio-button>
      </el-radio-group>
    </el-form-item>

    <el-form-item label="置顶">
      <el-switch
        :model-value="model.isTop"
        @update:model-value="(v: string | number | boolean) => patch({ isTop: Boolean(v) })"
      />
      <span class="article-meta-form__hint">置顶后排在列表最前</span>
    </el-form-item>

    <!--
      ⚠️ **表单里不再放「保存」按钮** ——
         页面顶部的保存条已经有一个。两个保存入口会让人困惑「哪个才是真的」。
         键盘提交仍可用（`@submit`）。
    -->
  </el-form>
</template>

<style scoped>
.article-meta-form {
  display: flex;
  flex-direction: column;
}

.article-meta-form__control {
  width: 100%;
}

.article-meta-form__visibility-icon {
  margin-right: var(--space-1);
  font-size: 13px;
  vertical-align: -2px;
}

.article-meta-form__hint {
  margin-left: var(--space-2);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}
</style>
