<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import PermissionTag from '@/components/common/PermissionTag.vue'
import FileIcon from '@/components/common/FileIcon.vue'
import {
  computePermissionState,
  displayEffective,
  permissionSubText,
  PERMISSION_OPTION_HINTS,
} from '@/utils/driveTree'
import type { Permission } from '@/types/enums'
import type { DriveNodeDetail } from '@/types/drive'
import { DRIVE_ROOT_ID as ROOT_ID } from '@/utils/driveConstants'

/**
 * 后台权限面板 —— 三段：自身标记 / 实际生效 / 继承来源
 *
 * ⚠️ **权限校验不在这里** —— 本组件只展示与编辑「意图」，
 *    保存由页面层调 api（组件不直接调接口）。
 *
 * ⚠️ **自身标记 ≠ 实际生效**。管理员的核心心智是「访客现在能不能看到」，
 *    所以两段必须同时在场，且**分属不同的语义**：
 *    - `permission` → 三选一的选中态（我要设成什么）
 *    - `effectivePermission` → 访客能不能看到（现在是什么）
 */

const props = defineProps<{
  /** 节点详情。null = 未选中任何节点 */
  detail: DriveNodeDetail | null
  /** 详情加载中 */
  loading?: boolean
  /**
   * 保存中 —— **由页面层控制**
   *
   * ⚠️ 为什么不由组件自己管：面板只负责「发意图」，
   *    真正调接口的是页面层（组件不直接调 api）。
   *    组件自己管 loading 就必须自己知道请求何时结束 ——
   *    成功时页面层会换成新的 detail 对象（好办），
   *    **失败时页面层不会换对象，loading 就永远卡住**。
   *
   *    交给页面层管，两种结局都能正确复位。
   */
  saving?: boolean
}>()

const emit = defineEmits<{
  /** 保存权限 —— 由页面层调 api */
  save: [permission: Permission]
  /** 跳到某个祖先 / 阻断者节点 */
  'jump-to': [nodeId: number]
  /**
   * 「移到公开目录」—— **一步到位的动作，不开对话框**
   *
   * ⚠️ **与「移动」是两个不同的动作**：
   *    - 本事件 = 移到根目录（契约 §2.2 根目录恒为公开），一步到位
   *    - 列表操作列的「移动」= 通用移动，管理员自己挑目标目录
   *    以前两者共用同一个「移动节点」对话框，且目标下拉里只有根目录一项 ——
   *    「移到公开目录」是唯一能用的语义，「移动」形同虚设。
   */
  'move-to-public': [node: DriveNodeDetail]
}>()
/** 三选一的当前编辑值 —— 与 `detail.permission` 不同即视为有改动 */
const draft = ref<Permission>('inherit')

/**
 * 根节点 ID —— 契约 §2.2 固定为 1
 *
 * ⚠️ **根目录的权限恒为 public，不可改**（契约 `50005`）。
 *    后端 `require_mutable` 会拒 —— 但前端也要挡住：
 *    否则管理员点「私有」→「保存」→ 弹一个「根目录不能执行该操作」的红条，
 *    白跑一轮请求，而 UI 上完全看不出这个操作是禁止的。
 *
 *    UI 设计 §3.3.3 与前端模块设计 §七 h 都要求「前端直接禁用」。
 */

/** 当前选中的节点是不是受保护的根目录 */
const isRoot = computed(() => props.detail?.id === ROOT_ID)

/**
 * 详情变化时重置草稿
 *
 * ⚠️ 用**对象身份**而不是 id：同一个节点在保存后也会被换成新对象
 *    （`effectivePermission` / `permissionSource` 重新算过了），
 *    对象身份变化正好是「这次编辑的结果已经落地」的信号，
 *    此时把草稿同步成新的 `permission`，`dirty` 自动变 false。
 */
watch(
  () => props.detail,
  (detail) => {
    draft.value = detail?.permission ?? 'inherit'
  },
  { immediate: true },
)

/** 是否有未保存的改动 */
const dirty = computed(() => {
  if (!props.detail) return false
  if (isRoot.value) return false
  return draft.value !== props.detail.permission
})

/** 权限显示状态 */
const state = computed(() => (props.detail ? computePermissionState(props.detail) : null))

/** 副文本 —— 组合 4/5 写「被 XXX 阻断」，不写「继承自 XXX」 */
const subText = computed(() => (state.value ? permissionSubText(state.value) : ''))

/** 是否处于「被阻断」状态 */
const blocked = computed(() => {
  if (!state.value) return false
  return state.value.type === 'public-blocked' || state.value.type === 'inherit-blocked'
})

/** 阻断者节点 ID —— 「去看阻断者」按钮用 */
const blockedNodeId = computed(() => {
  if (!state.value) return null
  if (state.value.type === 'public-blocked' || state.value.type === 'inherit-blocked') {
    return state.value.blockedNodeId
  }
  return null
})

/** 实际生效的展示值 */
const effectiveLabel = computed(() => {
  if (!props.detail) return ''
  if (blocked.value) return '私有（被阻断）'
  return displayEffective(props.detail) === 'public' ? '公开' : '私有'
})

/** 选中三选一 */
function select(value: Permission): void {
  // 根目录的权限不可改（契约 50005）—— 按钮已 disabled，这里再挡一层
  if (isRoot.value) return
  draft.value = value
}

/** 保存 */
function handleSave(): void {
  if (!props.detail || !dirty.value || props.saving) return
  emit('save', draft.value)
}
</script>

<template>
  <div class="permission-panel">
    <!-- 未选中节点 -->
    <div v-if="!detail" class="permission-panel__empty">
      <el-icon class="permission-panel__empty-icon"><Lock /></el-icon>
      <p class="permission-panel__empty-text">在左侧选择一个节点以查看并修改权限</p>
    </div>

    <div v-else class="permission-panel__body">
      <!-- 节点信息 -->
      <header class="permission-panel__head">
        <div class="permission-panel__title">
          <FileIcon :kind="detail.kind" :mime="detail.mime" :name="detail.name" />
          <span class="permission-panel__name" :title="detail.name">{{ detail.name }}</span>
        </div>
        <p class="permission-panel__path" :title="detail.path">/{{ detail.path }}</p>
      </header>

      <!-- 自身标记：三选一 -->
      <section class="permission-panel__section">
        <h3 class="permission-panel__label">自身标记</h3>
        <div
          class="permission-panel__segment"
          role="radiogroup"
          aria-label="自身标记"
          :aria-disabled="isRoot"
        >
          <button
            v-for="option in (['public', 'private', 'inherit'] as const)"
            :key="option"
            type="button"
            class="permission-panel__option"
            :class="{ 'permission-panel__option--on': draft === option }"
            role="radio"
            :aria-checked="draft === option"
            :disabled="isRoot"
            @click="select(option)"
          >
            <PermissionTag
              :variant="option"
              size="sm"
              :aria-label="`自身标记选项：${{ public: '公开', private: '私有', inherit: '继承' }[option]}`"
            />
          </button>
        </div>
        <p v-if="isRoot" class="permission-panel__hint permission-panel__hint--locked">
          根目录恒为公开，权限不可修改。
        </p>
        <p v-else class="permission-panel__hint">
          {{ PERMISSION_OPTION_HINTS[draft] }}
        </p>
      </section>

      <!-- 实际生效 -->
      <section class="permission-panel__section">
        <h3 class="permission-panel__label">实际生效</h3>
        <div
          class="permission-panel__effective"
          :class="{
            'permission-panel__effective--public': !blocked && detail.effectivePermission === 'public',
            'permission-panel__effective--private': !blocked && detail.effectivePermission === 'private',
            'permission-panel__effective--blocked': blocked,
          }"
        >
          <PermissionTag
            :variant="blocked ? 'blocked' : displayEffective(detail)"
            size="sm"
            :aria-label="`实际生效：${effectiveLabel}`"
          />
          <span class="permission-panel__effective-text">
            {{ blocked || displayEffective(detail) === 'private' ? '访客看不到这个节点' : '访客可以看到这个节点' }}
          </span>
        </div>

        <!-- 继承来源 / 阻断者 -->
        <p class="permission-panel__source">
          <template v-if="blockedNodeId !== null && state">
            <span class="permission-panel__source-label">
              {{ state.type === 'public-blocked' ? '你的设置未生效，被' : '被' }}
            </span>
            <button
              type="button"
              class="permission-panel__source-link"
              @click="emit('jump-to', blockedNodeId)"
            >
              /{{ state.type === 'public-blocked' || state.type === 'inherit-blocked' ? state.blockedPath : '' }}
            </button>
            <span>阻断</span>
          </template>
          <template v-else-if="state && state.type === 'inherit-public'">
            <span>继承自</span>
            <button
              v-if="state.sourceNodeId !== null"
              type="button"
              class="permission-panel__source-link"
              @click="emit('jump-to', state.sourceNodeId)"
            >
              /{{ state.sourcePath }}
            </button>
            <span v-else>/{{ state.sourcePath }}</span>
          </template>
          <template v-else>
            <span>{{ subText }}</span>
          </template>
        </p>
      </section>

      <!-- 阻断警告区（仅组合 4 / 5） -->
      <div v-if="blocked" class="permission-panel__warning">
        <p class="permission-panel__warning-text">
          上级目录是私有的，访客仍然看不到这个节点。
        </p>
        <div class="permission-panel__warning-actions">
          <el-button size="small" @click="blockedNodeId !== null && emit('jump-to', blockedNodeId)">
            去看阻断目录
          </el-button>
          <el-button size="small" type="primary" @click="emit('move-to-public', detail)">
            移到公开目录
          </el-button>
        </div>
      </div>

      <!-- 私有目录的额外提示 -->
      <p
        v-else-if="displayEffective(detail) === 'private' && detail.kind === 'dir'"
        class="permission-panel__note"
      >
        此目录下的内容对访客全部隐藏。
      </p>

      <!-- 祖先链 -->
      <section v-if="detail.ancestors.length > 0" class="permission-panel__section">
        <h3 class="permission-panel__label">位置</h3>
        <nav class="permission-panel__ancestors" aria-label="祖先链">
          <template v-for="(ancestor, index) in detail.ancestors" :key="ancestor.id">
            <span v-if="index > 0" class="permission-panel__ancestor-sep" aria-hidden="true">›</span>
            <button
              type="button"
              class="permission-panel__ancestor"
              @click="emit('jump-to', ancestor.id)"
            >
              {{ ancestor.name }}
            </button>
          </template>
        </nav>
      </section>

      <!-- 保存 -->
      <footer class="permission-panel__foot">
        <el-button
          type="primary"
          :disabled="!dirty"
          :loading="saving"
          @click="handleSave"
        >
          保存权限
        </el-button>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.permission-panel {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  background-color: var(--color-bg-surface);
}

.permission-panel__empty {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-8) var(--space-4);
  text-align: center;
}

.permission-panel__empty-icon {
  font-size: 32px;
  color: var(--color-text-placeholder);
}

.permission-panel__empty-text {
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.permission-panel__body {
  flex: 1;
  overflow-y: auto;
  padding: var(--space-4);
}

.permission-panel__head {
  padding-bottom: var(--space-3);
  border-bottom: 1px solid var(--color-border-lighter);
}

.permission-panel__title {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
}

.permission-panel__name {
  font-size: var(--font-size-body-lg);
  font-weight: 600;
  color: var(--color-text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.permission-panel__path {
  margin-top: var(--space-1);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.permission-panel__section {
  padding-top: var(--space-4);
}

.permission-panel__label {
  margin-bottom: var(--space-2);
  font-size: var(--font-size-micro);
  font-weight: 500;
  color: var(--color-text-secondary);
}

.permission-panel__segment {
  display: flex;
  gap: var(--space-1);
}

.permission-panel__option {
  flex: 1;
  padding: 4px 0;
  border: 1px solid var(--color-border);
  border-radius: var(--radius-sm);
  background-color: var(--color-bg-surface);
  cursor: pointer;
  transition: border-color var(--duration-fast) var(--ease-standard);
}

.permission-panel__option--on {
  border-color: var(--color-primary);
  background-color: var(--color-primary-light-9);
}

/* 根目录：不可改 */
.permission-panel__option:disabled {
  cursor: not-allowed;
  opacity: 0.55;
}

.permission-panel__hint--locked {
  color: var(--color-text-placeholder);
}

.permission-panel__hint {
  margin-top: var(--space-2);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.permission-panel__effective {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-3);
  border-radius: var(--radius-md);
  font-size: var(--font-size-caption);
}

.permission-panel__effective--public {
  background-color: var(--color-success-light-9);
  color: var(--color-public-on-light);
}

/* 「自己设的私有」（未阻断）—— 橙底，与 PermissionTag 的 private 标签一致 */
.permission-panel__effective--private {
  background-color: var(--color-warning-light-9);
  color: var(--color-private-on-light);
}

/* 「被祖先阻断」—— 紫底，与 PermissionTag 的 blocked 标签一致 */
.permission-panel__effective--blocked {
  background-color: var(--color-blocked-light-9);
  color: var(--color-blocked-on-light);
}

.permission-panel__effective-text {
  color: inherit;
}

.permission-panel__source {
  margin-top: var(--space-2);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.permission-panel__source-link {
  border: none;
  background: none;
  padding: 0;
  font-size: inherit;
  color: var(--color-primary);
  cursor: pointer;
  text-decoration: underline;
}

.permission-panel__warning {
  margin-top: var(--space-4);
  padding: var(--space-3);
  border-left: 3px solid var(--color-blocked);
  border-radius: var(--radius-sm);
  background-color: var(--color-blocked-light-9);
}

.permission-panel__warning-text {
  font-size: var(--font-size-caption);
  color: var(--color-text-primary);
}

.permission-panel__warning-actions {
  display: flex;
  gap: var(--space-2);
  margin-top: var(--space-2);
}

.permission-panel__note {
  margin-top: var(--space-3);
  padding: var(--space-2) var(--space-3);
  border-left: 3px solid var(--color-warning);
  border-radius: var(--radius-sm);
  background-color: var(--color-warning-light-9);
  font-size: var(--font-size-caption);
  color: var(--color-text-primary);
}

.permission-panel__ancestors {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--space-1);
  font-size: var(--font-size-micro);
}

.permission-panel__ancestor {
  border: none;
  background: none;
  padding: 0;
  font-size: inherit;
  color: var(--color-primary);
  cursor: pointer;
}

.permission-panel__ancestor-sep {
  color: var(--color-text-placeholder);
}

.permission-panel__foot {
  padding-top: var(--space-4);
  margin-top: var(--space-4);
  border-top: 1px solid var(--color-border-lighter);
}
</style>
