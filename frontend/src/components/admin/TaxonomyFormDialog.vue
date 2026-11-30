<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import TagColorPicker from '@/components/admin/TagColorPicker.vue'
import type { CategoryAdmin, TagAdmin } from '@/types/blog'
import type { TagColor } from '@/types/enums'

/**
 * 分类 / 标签新建编辑弹窗 —— **kind 分支**
 *
 * ⚠️ **字段清单来自契约的请求体表**：
 *    分类：名称 / 别名 / 描述 / 排序
 *    标签：名称 / 别名 / 颜色
 */

export type TaxonomyKind = 'category' | 'tag'

const props = withDefaults(
  defineProps<{
    /** 是否显示 */
    modelValue: boolean
    /** 种类 */
    kind: TaxonomyKind
    /** 编辑对象。`null` = 新建 */
    initial: CategoryAdmin | TagAdmin | null
    /** 提交中 */
    submitting?: boolean
    /** 字段级错误 */
    fieldError?: string | null
  }>(),
  {
    submitting: false,
    fieldError: null,
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  /** 提交 */
  submit: [payload: { name: string; slug?: string; description?: string | null; sortOrder?: number; color?: TagColor }]
}>()

/** 名称 */
const name = ref('')
/** 别名 */
const slug = ref('')
/** 描述 */
const description = ref('')
/** 排序值 */
const sortOrder = ref(0)
/** 颜色 */
const color = ref<TagColor>('default')

/** 是不是分类模式 */
const isCategory = computed(() => props.kind === 'category')

/** 打开时用 initial 填充表单 */
watch(
  () => props.modelValue,
  (open) => {
    if (!open) return
    const item = props.initial
    name.value = item?.name ?? ''
    slug.value = item?.slug ?? ''
    description.value = (item as CategoryAdmin | null)?.description ?? ''
    sortOrder.value = (item as CategoryAdmin | null)?.sortOrder ?? 0
    color.value = (item as TagAdmin | null)?.color ?? 'default'
  },
)

/** 能不能提交 */
const canSubmit = computed(() => name.value.trim() !== '')

function handleSubmit(): void {
  if (!canSubmit.value) return
  const payload: {
    name: string
    slug?: string
    description?: string | null
    sortOrder?: number
    color?: TagColor
  } = { name: name.value.trim() }

  // ⚠️ **slug 留空 = 后端自动生成** —— 传空串会重新生成，所以不传这个键
  if (slug.value.trim() !== '') payload.slug = slug.value.trim()

  if (isCategory.value) {
    payload.description = description.value.trim() === '' ? null : description.value.trim()
    payload.sortOrder = sortOrder.value
  } else {
    payload.color = color.value
  }

  emit('submit', payload)
}
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    :title="`${initial === null ? '新建' : '编辑'}${isCategory ? '分类' : '标签'}`"
    width="480px"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <el-form label-width="72px">
      <el-form-item label="名称" required :error="fieldError ?? undefined">
        <el-input v-model="name" placeholder="名称" maxlength="50" />
      </el-form-item>

      <el-form-item label="别名">
        <el-input v-model="slug" placeholder="留空自动生成" />
      </el-form-item>

      <!-- ⚠️ 分类有描述与排序，标签没有 -->
      <template v-if="isCategory">
        <el-form-item label="描述">
          <el-input v-model="description" type="textarea" :rows="2" placeholder="可选" />
        </el-form-item>

        <el-form-item label="排序">
          <el-input-number v-model="sortOrder" :min="0" :max="9999" />
        </el-form-item>
      </template>

      <!-- ⚠️ 标签有颜色 -->
      <el-form-item v-else label="颜色">
        <TagColorPicker v-model="color" />
      </el-form-item>
    </el-form>

    <template #footer>
      <el-button @click="emit('update:modelValue', false)">取消</el-button>
      <el-button type="primary" :loading="submitting" :disabled="!canSubmit" @click="handleSubmit">
        确定
      </el-button>
    </template>
  </el-dialog>
</template>
