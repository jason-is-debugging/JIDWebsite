<script setup lang="ts">
import { computed } from 'vue'
import MarkdownView from '@/components/markdown/MarkdownView.vue'
import StateBlock from '@/components/common/StateBlock.vue'
import { useSiteConfigStore } from '@/stores/siteConfig'
import { useSessionStore } from '@/stores/session'
import { initialOf, normalizeUrl } from '@/utils/format'
import { SOCIAL_LINK_KIND_ICONS } from '@/types/enums'

/**
 * 关于页：头像、昵称、社交链接、邮箱 + Markdown 正文
 */

const siteConfigStore = useSiteConfigStore()
const sessionStore = useSessionStore()

const config = computed(() => siteConfigStore.config)

const loading = computed(() => !siteConfigStore.loaded)
const notPublished = computed(() => siteConfigStore.notPublished)

const siteName = computed(() => config.value?.site_name || '关于')

const nickname = computed(() => config.value?.site_name ?? '')
const avatarUrl = computed(() => config.value?.avatar_url ?? null)
const initial = computed(() => initialOf(nickname.value || siteName.value))

const email = computed(() => config.value?.email ?? '')

/** 社交链接按 sort_order 升序 */
const links = computed(() =>
  [...(config.value?.social_links ?? [])].sort((a, b) => a.sort_order - b.sort_order),
)

/** 关于页正文 */
const aboutMd = computed(() => config.value?.about_md ?? '')

/** 正文为空时显示占位，仍展示头像与社交链接 */
const hasAbout = computed(() => aboutMd.value.trim().length > 0)

/** 已登录时在空态给出后台入口 */
const showAdminEntry = computed(() => sessionStore.isAuthenticated)
</script>

<template>
  <div class="about-view">
    <div class="front-container about-view__container">
      <StateBlock
        v-if="loading"
        status="loading"
        :loading="4"
      />

      <StateBlock
        v-else-if="siteConfigStore.loadError"
        status="error"
        :message="siteConfigStore.loadError"
        @retry="siteConfigStore.refresh"
      />

      <div v-else class="about-view__grid">
        <!-- 左栏：信息区 -->
        <aside class="about-view__aside">
          <div class="about-view__avatar">
            <img v-if="avatarUrl" :src="avatarUrl" :alt="nickname || siteName" />
            <span v-else class="about-view__avatar-text">{{ initial }}</span>
          </div>

          <h2 v-if="nickname" class="about-view__nickname">{{ nickname }}</h2>

          <nav v-if="links.length > 0" class="about-view__links" aria-label="社交链接">
            <a
              v-for="link in links"
              :key="link.name"
              class="about-view__link"
              :href="normalizeUrl(link.url)"
              target="_blank"
              rel="noopener noreferrer"
            >
              <el-icon class="about-view__link-icon">
                <component :is="SOCIAL_LINK_KIND_ICONS[link.kind]" />
              </el-icon>
              <span class="about-view__link-name">{{ link.name }}</span>
              <el-icon class="about-view__link-arrow"><ArrowRight /></el-icon>
            </a>
          </nav>

          <a v-if="email" class="about-view__email" :href="`mailto:${email}`">
            {{ email }}
          </a>
        </aside>

        <!-- 右栏：Markdown 正文 -->
        <section class="about-view__body">
          <h1 class="about-view__title">关于我</h1>

          <StateBlock
            v-if="notPublished"
            status="empty"
            empty-title="站点即将上线"
          />

          <div v-else-if="!hasAbout" class="about-view__placeholder">
            <p class="about-view__placeholder-text">尚未填写关于页正文</p>
            <RouterLink v-if="showAdminEntry" to="/admin/site-config" class="about-view__placeholder-link">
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

/* 左栏 sticky，滚动时跟随 */
.about-view__aside {
  position: sticky;
  top: 96px;
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.about-view__avatar {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 120px;
  height: 120px;
  border: 4px solid var(--color-bg-surface);
  border-radius: 50%;
  background-color: var(--color-bg-subtle);
  box-shadow: var(--shadow-1);
  overflow: hidden;
}

.about-view__avatar img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.about-view__avatar-text {
  font-size: var(--font-size-h1);
  font-weight: 700;
  color: var(--color-text-placeholder);
}

.about-view__nickname {
  font-size: var(--font-size-h3);
  font-weight: 600;
}

.about-view__links {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.about-view__link {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-2) var(--space-2);
  border-radius: var(--radius-md);
  color: var(--color-text-regular);
  font-size: var(--font-size-body);
  transition:
    color var(--duration-fast) var(--ease-standard),
    background-color var(--duration-fast) var(--ease-standard);
}

.about-view__link:hover {
  background-color: var(--color-primary-light-9);
  color: var(--color-primary);
}

.about-view__link-icon {
  font-size: 16px;
}

.about-view__link-name {
  flex: 1;
}

.about-view__link-arrow {
  font-size: 12px;
  opacity: 0;
  transition: opacity var(--duration-fast) var(--ease-standard);
}

.about-view__link:hover .about-view__link-arrow {
  opacity: 1;
}

.about-view__email {
  font-size: var(--font-size-body);
  color: var(--color-text-regular);
  word-break: break-all;
}

.about-view__email:hover {
  color: var(--color-primary);
}

.about-view__body {
  min-width: 0;
}

.about-view__title {
  font-size: var(--font-size-h1);
  font-weight: 600;
  line-height: 36px;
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

  .about-view__aside {
    position: static;
    align-items: center;
    text-align: center;
  }

  /* 移动端社交链接改横向图标排布 */
  .about-view__links {
    flex-direction: row;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--space-2);
  }

  .about-view__link {
    padding: var(--space-2);
  }

  .about-view__link-name,
  .about-view__link-arrow {
    display: none;
  }
}
</style>
