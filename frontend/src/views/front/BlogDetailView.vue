<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import MarkdownView from '@/components/markdown/MarkdownView.vue'
import ArticleMeta from '@/components/common/ArticleMeta.vue'
import ArticleToc from '@/components/common/ArticleToc.vue'
import TagCloud from '@/components/common/TagCloud.vue'
import BlogNotFoundPanel from '@/components/front/BlogNotFoundPanel.vue'
import { getPublicArticle, getPublicNeighbors, isSafeCoverUrl, resolveCoverUrl } from '@/api/blog'
import { useToc } from '@/composables/useToc'
import { useMediaQuery } from '@/composables/useMediaQuery'
import { updateDocumentTitle } from '@/router'
import type { ArticleDetail, ArticleNeighbor } from '@/types/blog'
import type { HeadingAnchor } from '@/types/markdown'

/**
 * 访客文章详情页
 *
 * 编排：封面 + 标题 + 元信息 + 正文 + 侧边目录 + 上一篇/下一篇。
 *
 * ⚠️ **正文走 `MarkdownView`** —— 一套渲染组件基线，不写第二套管线。
 * ⚠️ **目录的数据源是 `MarkdownView` 的 `ready` 事件** —— 不自己解析 Markdown。
 */

const route = useRoute()
const router = useRouter()

/** 移动端判定 —— <768px */
const isMobile = useMediaQuery('(max-width: 767px)')

/** 文章详情 */
const article = ref<ArticleDetail | null>(null)
/** 上一篇 / 下一篇 */
const neighbors = ref<{ prev: ArticleNeighbor | null; next: ArticleNeighbor | null }>({
  prev: null,
  next: null,
})
/** 加载中 */
const loading = ref(false)
/** 错误文案 */
const errorMessage = ref('')
/** 404 —— 不存在 / 私有 / 草稿 —— 三者一致 */
const notFound = ref(false)

/** 标题锚点 —— 由 `MarkdownView` 的 `ready` 事件提供 */
const headings = ref<HeadingAnchor[]>([])
/** 目录高亮 */
const { activeId } = useToc(headings)

/** 移动端目录抽屉 */
const tocDrawerVisible = ref(false)

/** 当前 slug */
const slug = computed(() => {
  const raw = route.params.slug
  return typeof raw === 'string' ? raw : ''
})

/** 封面地址 */
const coverSrc = computed(() => {
  const raw = article.value?.coverUrl ?? null
  if (raw === null) return null
  if (!isSafeCoverUrl(raw)) return null
  return resolveCoverUrl(raw)
})

/** 三态 */
const viewState = computed<'loading' | 'error' | 'ready'>(() => {
  if (loading.value) return 'loading'
  if (errorMessage.value !== '') return 'error'
  return 'ready'
})

/** 加载文章 */
async function load(slugValue: string): Promise<void> {
  if (slugValue === '') return
  loading.value = true
  errorMessage.value = ''
  notFound.value = false
  headings.value = []

  try {
    const detail = await getPublicArticle(slugValue)
    article.value = detail
    updateDocumentTitle(detail.title)
    // ⚠️ **相邻文章要单独调** —— 访客详情响应不含 prev / next
    //    失败不影响正文展示
    void loadNeighbors(slugValue)
  } catch {
    // ⚠️ **三种 404 完全一致** —— 不区分「不存在」与「权限不足」
    article.value = null
    notFound.value = true
    updateDocumentTitle('文章不存在')
  } finally {
    loading.value = false
  }
}

/** 加载上一篇 / 下一篇 */
async function loadNeighbors(slugValue: string): Promise<void> {
  try {
    const res = await getPublicNeighbors(slugValue)
    neighbors.value = { prev: res.prev, next: res.next }
  } catch {
    neighbors.value = { prev: null, next: null }
  }
}

/**
 * 跳到某个标题
 *
 * ⚠️ **`scrollIntoView` 而不是 `window.scrollTo`** ——
 *    `scroll-margin-top` 只有配合 `scrollIntoView` 才生效。
 *
 * ⚠️ **更新 hash 用 `history.replaceState` 而不是 `router.push`** ——
 *    锚点跳转**不应该在浏览历史里堆记录**（点 10 次目录要按 10 次返回）。
 *
 * ⚠️ **同时要手动更新 `activeId`** —— 手动点击目录后高亮要立刻跟上，
 *    而不是等滚动动画结束才更新。
 */
function navigateTo(id: string): void {
  const el = document.getElementById(id)
  if (el === null) return

  // ⚠️ 先更新高亮 —— 手动点击必须立刻反映
  activeId.value = id

  // ⚠️ **降级要在 JS 里判断** —— `behavior: 'smooth'` 是显式指定的，
  //    不受 CSS `scroll-behavior: auto` 影响
  const reduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches
  el.scrollIntoView({ behavior: reduced ? 'auto' : 'smooth', block: 'start' })

  // ⚠️ 键盘用户必须知道跳到哪了 —— 只滚动不移动焦点，屏幕阅读器会以为什么都没发生
  el.setAttribute('tabindex', '-1')
  el.focus({ preventScroll: true })
  el.removeAttribute('tabindex')

  const url = new URL(window.location.href)
  url.hash = `#${id}`
  window.history.replaceState(window.history.state, '', url)
}

/** 目录高亮 —— 手动点击时立即更新 */
function handleTocNavigate(id: string): void {
  navigateTo(id)
  tocDrawerVisible.value = false
}

onMounted(() => {
  void load(slug.value)
})

// 路由参数变化 → 重新加载（同一路由下换文章）
watch(slug, (value) => {
  void load(value)
})
</script>

<template>
  <div class="blog-detail-view">
    <!-- 加载骨架 -->
    <div v-if="viewState === 'loading'" class="blog-detail-view__skeleton">
      <span class="blog-detail-view__skeleton-line blog-detail-view__skeleton-line--title" />
      <span class="blog-detail-view__skeleton-line" />
      <span class="blog-detail-view__skeleton-line blog-detail-view__skeleton-line--short" />
    </div>

    <!--
      ⚠️ **404 面板** —— 不存在 / 私有 / 草稿 显示同样的文案
      ⚠️ **不能显示「权限不足」** —— 泄露资源存在性
    -->
    <BlogNotFoundPanel v-else-if="notFound" visible />

    <!-- 错误态 -->
    <div v-else-if="viewState === 'error'" class="blog-detail-view__error">
      <p class="blog-detail-view__error-text">{{ errorMessage }}</p>
      <el-button type="primary" @click="load(slug)">重新加载</el-button>
    </div>

    <template v-else-if="article !== null">
      <div class="blog-detail-view__body">
        <!-- 正文列 -->
        <article class="blog-detail-view__article">
          <!-- 封面 -->
          <div v-if="coverSrc !== null" class="blog-detail-view__cover">
            <img :src="coverSrc" alt="" class="blog-detail-view__cover-img" />
          </div>

          <h1 class="blog-detail-view__title">{{ article.title }}</h1>

          <ArticleMeta
            :article="article"
            :reading-minutes="article.readingMinutes"
            @filter-category="(slug) => router.push({ name: 'front-blog', query: { cat: slug } })"
            @filter-tag="(slug) => router.push({ name: 'front-blog', query: { tag: slug } })"
          />

          <!--
            ⚠️ **目录数据源** —— `ready` 事件吐出的 headings
            ⚠️ **正文渲染走 MarkdownView** —— 一套渲染组件基线
          -->
          <MarkdownView :source="article.contentMd" @ready="headings = $event" />

          <!-- 详情页的标签是链接，不是筛选器 -->
          <div v-if="article.tags.length > 0" class="blog-detail-view__tags">
            <TagCloud
              :tags="article.tags"
              :selected="[]"
              mode="and"
              readonly
              @toggle="(slug) => router.push({ name: 'front-blog', query: { tag: slug } })"
            />
          </div>

          <!--
            上一篇 / 下一篇
            ⚠️ **无则不显示那一侧** —— 空占位会让页面看起来像坏了
            ⚠️ **显示标题** —— 不是「上一篇」三个字
          -->
          <nav v-if="neighbors.prev !== null || neighbors.next !== null" class="article-neighbors" aria-label="上一篇 / 下一篇">
            <RouterLink
              v-if="neighbors.prev !== null"
              :to="{ name: 'front-blog-detail', params: { slug: neighbors.prev.slug } }"
              class="article-neighbors__item"
            >
              <span class="article-neighbors__label">上一篇</span>
              <span class="article-neighbors__title">{{ neighbors.prev.title }}</span>
            </RouterLink>

            <RouterLink
              v-if="neighbors.next !== null"
              :to="{ name: 'front-blog-detail', params: { slug: neighbors.next.slug } }"
              class="article-neighbors__item article-neighbors__item--next"
            >
              <span class="article-neighbors__label">下一篇</span>
              <span class="article-neighbors__title">{{ neighbors.next.title }}</span>
            </RouterLink>
          </nav>
        </article>

        <!-- 桌面端侧边目录 -->
        <aside v-if="!isMobile" class="blog-detail-view__toc">
          <ArticleToc :headings="headings" :active-id="activeId" @navigate="handleTocNavigate" />
        </aside>
      </div>

      <!-- 移动端目录按钮 -->
      <div v-if="isMobile && headings.length > 0" class="blog-detail-view__toc-mobile">
        <el-button @click="tocDrawerVisible = true">目录</el-button>
      </div>

      <el-drawer v-if="isMobile" v-model="tocDrawerVisible" title="目录" direction="btt" size="60%">
        <ArticleToc :headings="headings" :active-id="activeId" @navigate="handleTocNavigate" />
      </el-drawer>
    </template>
  </div>
</template>

<style scoped>
.blog-detail-view {
  max-width: var(--layout-content-max);
  margin: 0 auto;
  padding: var(--space-6) var(--space-5) var(--space-8);
}

.blog-detail-view__body {
  display: flex;
  gap: var(--space-6);
  align-items: flex-start;
}

.blog-detail-view__article {
  flex: 1;
  min-width: 0;
  /* ⚠️ **正文行宽固定 720px** —— 200% 缩放不撑破（设计基调 §5.8） */
  max-width: var(--layout-reading-max);
  margin: 0 auto;
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.blog-detail-view__cover {
  aspect-ratio: 21 / 9;
  overflow: hidden;
  border-radius: var(--radius-md);
  background-color: var(--color-bg-subtle);
}

.blog-detail-view__cover-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}

.blog-detail-view__title {
  margin: 0;
  font-size: var(--font-size-h1);
  line-height: var(--line-height-h1);
  color: var(--color-text-primary);
  overflow-wrap: anywhere;
}

.blog-detail-view__tags {
  padding-top: var(--space-3);
  border-top: 1px solid var(--color-border-lighter);
}

.blog-detail-view__toc {
  flex-shrink: 0;
  width: 240px;
  position: sticky;
  top: calc(var(--layout-header-height) + var(--space-4));
  max-height: calc(100vh - var(--layout-header-height) - var(--space-6));
  overflow-y: auto;
}

.blog-detail-view__toc-mobile {
  display: flex;
  justify-content: center;
  padding-top: var(--space-4);
}

/* 上一篇 / 下一篇 */
.article-neighbors {
  display: flex;
  gap: var(--space-3);
  margin-top: var(--space-5);
  padding-top: var(--space-4);
  border-top: 1px solid var(--color-border-lighter);
}

.article-neighbors__item {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  padding: var(--space-3);
  border: 1px solid var(--color-border-lighter);
  border-radius: var(--radius-md);
  text-decoration: none;
  color: inherit;
  transition: border-color var(--duration-fast) var(--ease-standard);
}

.article-neighbors__item:hover {
  border-color: var(--color-primary-light-5);
}

.article-neighbors__item:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

.article-neighbors__item--next {
  text-align: right;
}

.article-neighbors__label {
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.article-neighbors__title {
  font-size: var(--font-size-caption);
  color: var(--color-text-primary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* 加载骨架 */
.blog-detail-view__skeleton {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

.blog-detail-view__skeleton-line {
  display: block;
  height: 12px;
  border-radius: var(--radius-sm);
  background-color: var(--color-bg-subtle);
  animation: blog-detail-shimmer 1.2s linear infinite;
}

.blog-detail-view__skeleton-line--title {
  height: 24px;
  width: 60%;
}

.blog-detail-view__skeleton-line--short {
  width: 40%;
}

@keyframes blog-detail-shimmer {
  0% {
    opacity: 1;
  }
  50% {
    opacity: 0.55;
  }
  100% {
    opacity: 1;
  }
}

.blog-detail-view__error {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-8) var(--space-4);
  text-align: center;
}

.blog-detail-view__error-text {
  font-size: var(--font-size-body);
  color: var(--color-danger);
}

@media (max-width: 1279px) {
  .blog-detail-view__toc {
    width: 200px;
  }
}

@media (max-width: 767px) {
  .blog-detail-view {
    padding: var(--space-4) var(--space-4) var(--space-6);
  }

  .blog-detail-view__body {
    flex-direction: column;
  }

  .article-neighbors {
    flex-direction: column;
  }

  .article-neighbors__item--next {
    text-align: left;
  }
}
</style>
