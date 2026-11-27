<script setup lang="ts">
import { computed } from 'vue'
import MarkdownView from '@/components/markdown/MarkdownView.vue'
import AboutProfile from '@/components/front/AboutProfile.vue'
import StateBlock from '@/components/common/StateBlock.vue'
import { useSiteConfigStore } from '@/stores/siteConfig'
import { useSessionStore } from '@/stores/session'

/**
 * 关于页
 *
 * 两栏不对称布局：左 280px sticky 信息区 + 右 720px 阅读区。
 * 正文走统一的 MarkdownView，与博客详情完全一致
 */

const siteConfigStore = useSiteConfigStore()
const sessionStore = useSessionStore()

const config = computed(() => siteConfigStore.config)

const loading = computed(() => !siteConfigStore.loaded)
const notPublished = computed(() => siteConfigStore.notPublished)

/** 关于页正文 */
const aboutMd = computed(() => config.value?.aboutMd ?? '')

/** 正文为空时显示占位，仍展示头像与社交链接 */
const hasAbout = computed(() => aboutMd.value.trim().length > 0)

/** 已登录时在空态给出后台入口 */
const showAdminEntry = computed(() => sessionStore.isAuthenticated)
</script>

<template>
  <div class="about-view">
    <div class="front-container about-view__container">
      <StateBlock v-if="loading" status="loading" :loading="4" />

      <StateBlock
        v-else-if="siteConfigStore.loadError"
        status="error"
        :message="siteConfigStore.loadError"
        @retry="siteConfigStore.refresh"
      />

      <div v-else-if="config" class="about-view__grid">
        <!-- 左栏：信息区 -->
        <AboutProfile :config="config" />

        <!-- 右栏：Markdown 正文 -->
        <section class="about-view__body">
          <h1 class="about-view__title">关于我</h1>

          <StateBlock v-if="notPublished" status="empty" empty-title="站点即将上线" />

          <div v-else-if="!hasAbout" class="about-view__placeholder">
            <p class="about-view__placeholder-text">尚未填写关于页正文</p>
            <RouterLink
              v-if="showAdminEntry"
              to="/admin/site-config"
              class="about-view__placeholder-link"
            >
              去后台填写 →
            </RouterLink>
          </div>

          <MarkdownView v-else :source="aboutMd" />
        </section>
      </div>
    </div>
  </div>
</template>

<style scoped>
.about-view {
  padding: var(--space-7) 0 var(--space-8);
}

.about-view__container {
  max-width: var(--layout-content-max);
}

.about-view__grid {
  display: grid;
  grid-template-columns: 280px minmax(0, 1fr);
  gap: var(--space-8);
  align-items: start;
}

.about-view__body {
  min-width: 0;
}

.about-view__title {
  font-size: var(--font-size-h1);
  font-weight: 600;
  line-height: var(--line-height-h1);
  margin-bottom: var(--space-5);
}

.about-view__placeholder {
  padding: var(--space-6);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-subtle);
}

.about-view__placeholder-text {
  font-size: var(--font-size-body-lg);
  color: var(--color-text-secondary);
}

.about-view__placeholder-link {
  display: inline-block;
  margin-top: var(--space-3);
  font-size: var(--font-size-body);
  color: var(--color-primary);
}

@media (max-width: 767px) {
  .about-view {
    padding: var(--space-5) 0 var(--space-7);
  }

  .about-view__grid {
    grid-template-columns: 1fr;
    gap: var(--space-5);
  }
}
</style>
