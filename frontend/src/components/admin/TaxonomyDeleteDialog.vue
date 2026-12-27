<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useDialogWidth } from '@/composables/useDialogWidth'
import type { CategoryDeletePreview, TagDeletePreview } from '@/types/blog'

/**
 * 删除分类 / 标签的影响提示 + 策略选择 + 二次确认
 *
 * ⚠️ **选项只渲染后端给的 `strategies`** —— 前端**不推导**可用策略。
 *    后端给什么就显示什么（契约 §六.8）。
 *
 * ⚠️ **文章标题用文本插值** —— 标题是纯文本，**不能用 `v-html`**。
 *
 * ⚠️ **`delete_articles` 需要二次确认** —— >10 篇时要求手动输入文章数量。
 */

export type TaxonomyKind = 'category' | 'tag'

/**
 * 分类删除策略
 *
 * ⚠️ **前端只把后端给的策略透传**，不做推导 ——
 *    但类型上收敛成闭集，避免拼错字符串。
 */
export type CategoryDeleteStrategy = 'migrate' | 'uncategorize' | 'delete_articles'

/** 标签删除策略 */
export type TagDeleteStrategy = 'unbind' | 'delete_articles'

const props = withDefaults(
  defineProps<{
    /** 是否显示 */
    modelValue: boolean
    /** 种类 */
    kind: TaxonomyKind
    /** 影响预检结果。`null` = 还在加载 */
    impact: CategoryDeletePreview | TagDeletePreview | null
    /** 提交中 */
    submitting?: boolean
  }>(),
  {
    submitting: false,
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: boolean]
  /**
   * 确认删除
   *
   * ⚠️ **载荷是两种策略的并集** —— 分类页用前三种，标签页用后两种。
   *    页面侧再按自己的 kind 收窄（收窄失败就是后端给了不该给的策略，
   *    那时页面会报错而不是静默执行错误的删除）。
   */
  confirm: [strategy: CategoryDeleteStrategy | TagDeleteStrategy, targetCategoryId?: number]
}>()

/** 当前策略 */
const strategy = ref<CategoryDeleteStrategy | TagDeleteStrategy | ''>('')
/** 迁移目标分类 id */
const targetCategoryId = ref<number | null>(null)
/** 手动确认输入 */
const confirmText = ref('')

/**
 * 弹窗宽度 —— 移动端全屏
 *
 * ⚠️ **560px 在 375px 视口下必然溢出** —— 「确认删除」按钮会被挤出屏幕。
 */
const dialogWidth = useDialogWidth('560px')

/** 是不是分类 */
const isCategory = computed(() => props.kind === 'category')

/** 实体名 */
const entityName = computed(() => {
  if (props.impact === null) return ''
  return isCategory.value
    ? (props.impact as CategoryDeletePreview).category.name
    : (props.impact as TagDeletePreview).tag.name
})

/** 受影响文章数 */
const affectedCount = computed(() => {
  if (props.impact === null) return 0
  return props.impact.affectedArticles
})

/** 受影响文章列表 */
const articles = computed(() => {
  if (props.impact === null) return []
  return props.impact.articles
})

/**
 * 可选策略 —— **直接用后端给的**
 *
 * ⚠️ **不做任何过滤或补充** —— 后端已经根据「有没有别的分类」
 *    决定好给哪些策略了。
 *
 * ⚠️ **只做类型收窄** —— 后端的 `value` 是字符串，
 *    前端收敛到已知的策略闭集；不认识的策略**不显示**（而不是猜）。
 */
const strategies = computed(() => {
  if (props.impact === null) return []
  const known: (CategoryDeleteStrategy | TagDeleteStrategy)[] = [
    'migrate',
    'uncategorize',
    'delete_articles',
    'unbind',
  ]
  return props.impact.strategies.filter((s): s is (typeof props.impact)['strategies'][number] =>
    known.includes(s.value as CategoryDeleteStrategy | TagDeleteStrategy),
  )
})

/** 可迁移目标 —— 只有分类有 */
const migrateTargets = computed(() => {
  if (props.impact === null || !isCategory.value) return []
  return (props.impact as CategoryDeletePreview).migrateTargets
})

/**
 * 策略的说明行
 *
 * ⚠️ **每个选项要有一行说明** —— 三个策略的名字本身不足以让管理员
 *    判断后果：「置为未分类」听起来像「文章会消失」，实际上文章还在。
 *    一行说明消除歧义。
 *
 * ⚠️ **说明文案由前端写** —— 后端只给 `label`（选项名），
 *    说明是界面语义，不是后端数据。
 */
const STRATEGY_HINTS: Record<string, string> = {
  migrate: '这些文章会移到下面选中的分类，文章本身不变。',
  uncategorize: '保留全部文章，只把分类清空。文章仍在列表里，只是不再属于任何分类。',
  delete_articles: '受影响的文章会一起被删除，无法撤销。',
  unbind: '保留全部文章，只解除与这个标签的关联。',
}

/** 打开时选中后端给的默认策略
 *
 * ⚠️ **后端预检响应里没有 `default_option` 字段** ——
 *    后端只给 `strategies` 数组，第一项就是默认策略
 *    （后端按「空分类 → delete / 有文章 → uncategorize」的顺序生成）。
 *
 * ⚠️ **要同时 watch `strategies`，不能只 watch `modelValue`** ——
 *    影响预检是**异步**的：页面先打开对话框（`impact = null`），
 *    预检回来后才填 `impact`。只 watch `modelValue` 的话，
 *    那一刻 `strategies` 还是空的 → 选中的策略是 `''` →
 *    **一个 radio 都不选中**，用户看到的是「三个选项都没选」。
 */
watch(
  [() => props.modelValue, strategies],
  ([open, list]) => {
    if (!open) return
    // ⚠️ **已经有选中的策略就别覆盖** —— 用户自己改过之后
    //    `impact` 可能又更新（不应该，但覆盖用户的选择更糟）
    if (strategy.value !== '') return
    strategy.value = (list[0]?.value ?? '') as
      | CategoryDeleteStrategy
      | TagDeleteStrategy
      | ''
  },
  { immediate: true },
)

/**
 * 每次「重新打开」都要重置表单
 *
 * ⚠️ **与上面那个 watch 分开** —— 重置是无条件的（每次打开都是新的一次操作），
 *    选中默认策略是有条件的（不覆盖用户已有的选择）。
 */
watch(
  () => props.modelValue,
  (open, wasOpen) => {
    // ⚠️ **只在「关 → 开」时重置** —— 初次挂载就是 true 时不该重置
    if (!open || wasOpen === undefined) return
    strategy.value = ''
    targetCategoryId.value = null
    confirmText.value = ''
  },
)

/** 是否需要手动输入确认 */
const needsManualConfirm = computed(() => {
  if (strategy.value !== 'delete_articles') return false
  // ⚠️ **> 10 篇时要求手动输入文章数量**（需求 §2.5.2）
  return affectedCount.value > 10
})

/** 能不能提交 */
const canSubmit = computed(() => {
  if (props.impact === null) return false
  if (strategy.value === '') return false
  if (strategy.value === 'migrate' && targetCategoryId.value === null) return false
  if (needsManualConfirm.value && confirmText.value.trim() !== String(affectedCount.value)) {
    return false
  }
  return true
})

function handleSubmit(): void {
  if (!canSubmit.value) return
  if (strategy.value === '') return
  if (strategy.value === 'migrate') {
    emit('confirm', strategy.value, targetCategoryId.value ?? undefined)
    return
  }
  emit('confirm', strategy.value)
}
</script>

<template>
  <el-dialog
    :model-value="modelValue"
    :title="`删除${isCategory ? '分类' : '标签'}`"
    :width="dialogWidth"
    :close-on-click-modal="false"
    @update:model-value="emit('update:modelValue', $event)"
  >
    <!-- 加载态 -->
    <el-skeleton v-if="impact === null" :rows="3" animated />

    <template v-else>
      <p class="taxonomy-delete__summary">
        将删除「{{ entityName }}」，影响
        <strong>{{ affectedCount }}</strong> 篇文章
      </p>

      <!-- ⚠️ **没有文章 → 轻量确认**，不带选项 -->
      <p v-if="affectedCount === 0" class="taxonomy-delete__hint">
        这个{{ isCategory ? '分类' : '标签' }}下没有文章，可以直接删除。
      </p>

      <!-- ⚠️ **有文章 → 给后端给的选项** -->
      <template v-else>
        <!--
          ⚠️ **竖排 radio，每项下面一行说明** ——
             说明消除「置为未分类 = 文章消失」这类歧义。
        -->
        <el-radio-group v-model="strategy" class="taxonomy-delete__options">
          <div
            v-for="opt in strategies"
            :key="opt.value"
            class="taxonomy-delete__option"
            :class="{ 'taxonomy-delete__option--danger': opt.value === 'delete_articles' }"
          >
            <el-radio :value="opt.value">{{ opt.label }}</el-radio>
            <p class="taxonomy-delete__option-hint">
              {{ STRATEGY_HINTS[opt.value] ?? '' }}
            </p>
          </div>
        </el-radio-group>

        <!-- ⚠️ **迁移目标下拉** —— 只在选了 migrate 时显示 -->
        <el-select
          v-if="strategy === 'migrate'"
          v-model="targetCategoryId"
          placeholder="选择迁移到哪个分类"
          class="taxonomy-delete__target"
        >
          <el-option
            v-for="target in migrateTargets"
            :key="target.id"
            :value="target.id"
            :label="`${target.name}（${target.articleCount} 篇）`"
          />
        </el-select>

        <!-- 受影响文章列表 —— ⚠️ **标题用文本插值**，不能用 v-html -->
        <div v-if="articles.length > 0" class="taxonomy-delete__articles">
          <p class="taxonomy-delete__articles-title">受影响文章：</p>
          <ul>
            <li v-for="a in articles" :key="a.id">{{ a.title }}</li>
          </ul>
          <p v-if="affectedCount > articles.length" class="taxonomy-delete__truncated">
            还有 {{ affectedCount - articles.length }} 篇未列出
          </p>
        </div>
      </template>

      <!-- ⚠️ **delete_articles → 二次确认 + 明示后果** -->
      <template v-if="strategy === 'delete_articles'">
        <!--
          ⚠️ **警示条要带具体数量** —— 「会连带删除文章」没有数量，
             管理员不知道是 3 篇还是 300 篇。
        -->
        <el-alert
          type="error"
          :closable="false"
          show-icon
          :title="`此操作会连带删除 ${affectedCount} 篇文章，不可撤销`"
        />
        <el-input
          v-if="needsManualConfirm"
          v-model="confirmText"
          :placeholder="`请输入 ${affectedCount} 以确认`"
          class="taxonomy-delete__confirm-input"
        />
      </template>
    </template>

    <template #footer>
      <el-button @click="emit('update:modelValue', false)">取消</el-button>
      <el-button type="danger" :loading="submitting" :disabled="!canSubmit" @click="handleSubmit">
        确认删除
      </el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.taxonomy-delete__summary {
  margin: 0 0 var(--space-3);
  font-size: var(--font-size-body);
  color: var(--color-text-primary);
}

.taxonomy-delete__hint {
  margin: 0;
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.taxonomy-delete__options {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  gap: var(--space-3);
  margin-bottom: var(--space-3);
}

/* 每个选项 = radio + 一行说明 */
.taxonomy-delete__option {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.taxonomy-delete__option-hint {
  margin: 0;
  padding-left: var(--space-5);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
  line-height: var(--line-height-caption);
}

/**
 * ⚠️ **「连带删除文章」用红字 + 无底色** ——
 *    危险项靠文字色区分足够 —— 它旁边还有一条明确的红色警示条
 *    承担更强的警示。给 radio 本身加红色底会变成
 *    「一个红色块 + 一个红色条」，过度。
 */
.taxonomy-delete__option--danger :deep(.el-radio__label) {
  color: var(--color-danger);
  font-weight: 600;
}

.taxonomy-delete__target {
  width: 100%;
  margin-bottom: var(--space-3);
}

.taxonomy-delete__articles {
  margin-top: var(--space-3);
}

.taxonomy-delete__articles-title {
  margin: 0 0 var(--space-1);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.taxonomy-delete__articles ul {
  margin: 0;
  padding-left: var(--space-5);
  font-size: var(--font-size-caption);
  color: var(--color-text-regular);
  /* ⚠️ **列表限高** —— 全屏弹窗里几十个标题会把「确认删除」推到屏外 */
  max-height: 160px;
  overflow-y: auto;
}

.taxonomy-delete__truncated {
  margin: var(--space-1) 0 0;
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.taxonomy-delete__confirm-input {
  margin-top: var(--space-3);
}
</style>
