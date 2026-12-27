<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { ApiCode, ApiError } from '@/types/common'
import { normalizeCode } from '@/utils/error'
import type { DriveSearchHit, DriveSearchResponse } from '@/types/phaseFour'

/**
 * 网盘文件搜索框 —— 访客 / 后台共用
 *
 * ⚠️ **模糊匹配与权限剪枝都在服务端**（N-01），前端不做内存过滤 ——
 *    访客侧内存里本来就没有私有节点。
 * ⚠️ 输入用请求序号丢弃过期响应，快速输入不会显示旧结果。
 * ⚠️ 结果点击 emit('locate')，由页面决定怎么展开树与高亮（N-02）。
 */

const props = withDefaults(
  defineProps<{
    /** 搜索接口。两个端的路径与鉴权不同，由页面注入 */
    search: (q: string) => Promise<DriveSearchResponse<DriveSearchHit>>
    placeholder?: string
  }>(),
  { placeholder: '搜索文件名' },
)

const emit = defineEmits<{
  /** 点击搜索结果，页面负责跳转并高亮 */
  locate: [hit: DriveSearchHit]
  /** 搜索失败 —— 页面弹提示 */
  error: [message: string]
}>()

const keyword = ref('')
const results = ref<DriveSearchHit[]>([])
const open = ref(false)
const loading = ref(false)
const errorMessage = ref<string | null>(null)

let requestSeq = 0
let timer: number | undefined

/** 只有输入至少 1 个字符才发请求 */
watch(keyword, (value) => {
  window.clearTimeout(timer)
  const q = value.trim()
  if (q === '') {
    requestSeq += 1
    results.value = []
    open.value = false
    errorMessage.value = null
    loading.value = false
    return
  }
  // 150ms 轻量防抖：避免每敲一个字都发一次请求
  timer = window.setTimeout(() => {
    void runSearch(q)
  }, 150)
})

async function runSearch(q: string): Promise<void> {
  const seq = ++requestSeq
  loading.value = true
  errorMessage.value = null
  open.value = true
  try {
    const res = await props.search(q)
    if (seq !== requestSeq) return
    results.value = res.items
  } catch (err) {
    if (seq !== requestSeq) return
    results.value = []
    errorMessage.value =
      err instanceof ApiError && normalizeCode(err.code) === ApiCode.PARAM_INVALID
        ? '搜索关键词太短，请换个词'
        : '搜索失败，请稍后再试'
    emit('error', errorMessage.value)
  } finally {
    if (seq === requestSeq) loading.value = false
  }
}

/** 点结果 —— 关闭下拉并交给页面定位 */
function handleSelect(hit: DriveSearchHit): void {
  open.value = false
  keyword.value = hit.name
  emit('locate', hit)
}

/** 点外面关闭下拉 */
function handleBlur(): void {
  window.setTimeout(() => {
    open.value = false
  }, 120)
}

onBeforeUnmount(() => {
  window.clearTimeout(timer)
})

/** 下拉是否显示 */
const showPanel = computed(() => open.value && keyword.value.trim() !== '')
</script>

<template>
  <div class="drive-search">
    <div class="drive-search__field">
      <el-icon class="drive-search__icon"><Search /></el-icon>
      <input
        v-model="keyword"
        type="search"
        class="drive-search__input"
        :placeholder="placeholder"
        aria-label="搜索文件名"
        autocomplete="off"
        @focus="keyword.trim() !== '' && (open = true)"
        @blur="handleBlur"
      />
    </div>

    <div v-if="showPanel" class="drive-search__panel" role="listbox" aria-label="搜索结果">
      <p v-if="loading" class="drive-search__hint">搜索中…</p>
      <p v-else-if="errorMessage" class="drive-search__hint drive-search__hint--error">
        {{ errorMessage }}
      </p>
      <p v-else-if="results.length === 0" class="drive-search__hint">没有找到匹配的文件</p>
      <ul v-else class="drive-search__list">
        <li v-for="hit in results" :key="hit.id" role="option">
          <button type="button" class="drive-search__item" @mousedown.prevent="handleSelect(hit)">
            <span class="drive-search__name">{{ hit.name }}</span>
            <span class="drive-search__path">/{{ hit.path }}</span>
          </button>
        </li>
      </ul>
    </div>
  </div>
</template>

<style scoped>
.drive-search {
  position: relative;
  max-width: 420px;
}

.drive-search__field {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  height: var(--layout-control-height);
  padding: 0 var(--space-3);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
}

.drive-search__field:focus-within {
  border-color: var(--color-primary);
}

.drive-search__icon {
  flex-shrink: 0;
  color: var(--color-text-secondary);
}

.drive-search__input {
  width: 100%;
  min-width: 0;
  border: none;
  outline: none;
  background: transparent;
  font-size: var(--font-size-caption);
  color: var(--color-text-primary);
}

.drive-search__panel {
  position: absolute;
  top: calc(100% + var(--space-1));
  left: 0;
  right: 0;
  z-index: var(--layout-z-drawer);
  max-height: 320px;
  overflow-y: auto;
  border: 1px solid var(--color-border-light);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
  box-shadow: var(--shadow-2);
}

.drive-search__list {
  list-style: none;
}

.drive-search__item {
  display: flex;
  flex-direction: column;
  gap: 2px;
  width: 100%;
  padding: var(--space-2) var(--space-3);
  border: none;
  background: transparent;
  text-align: left;
  cursor: pointer;
}

.drive-search__item:hover {
  background-color: var(--color-primary-light-9);
}

.drive-search__name {
  font-size: var(--font-size-caption);
  color: var(--color-text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.drive-search__path {
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.drive-search__hint {
  padding: var(--space-3);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
  text-align: center;
}

.drive-search__hint--error {
  color: var(--color-danger);
}

@media (max-width: 767px) {
  .drive-search {
    max-width: none;
  }
}
</style>
