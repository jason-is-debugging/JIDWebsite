<script setup lang="ts">
import { computed } from 'vue'
import type { PublicSiteConfig } from '@/types/siteConfig'
import { initialOf, normalizeUrl } from '@/utils/format'
import { SOCIAL_LINK_KIND_ICONS } from '@/types/enums'

/**
 * 关于页左栏信息区
 *
 * 头像、昵称、社交链接、邮箱。
 * 任一配置为空则该块不渲染，不留空位
 */

const props = defineProps<{
  /** 已发布站点配置 */
  config: PublicSiteConfig
}>()

const nickname = computed(() => props.config.siteName)
const avatarUrl = computed(() => props.config.avatarUrl ?? null)
const initial = computed(() => initialOf(nickname.value))

const email = computed(() => props.config.email ?? '')

/** 社交链接按 sort_order 升序 */
const links = computed(() =>
  [...props.config.socialLinks].sort((a, b) => a.sortOrder - b.sortOrder),
)
</script>

<template>
  <aside class="about-profile">
    <div class="about-profile__avatar">
      <img v-if="avatarUrl" :src="avatarUrl" :alt="nickname" />
      <span v-else class="about-profile__avatar-text">{{ initial }}</span>
    </div>

    <h2 v-if="nickname" class="about-profile__nickname">{{ nickname }}</h2>

    <nav v-if="links.length > 0" class="about-profile__links" aria-label="社交链接">
      <a
        v-for="link in links"
        :key="link.name"
        class="about-profile__link"
        :href="normalizeUrl(link.url)"
        :title="link.name"
        target="_blank"
        rel="noopener noreferrer"
      >
        <el-icon class="about-profile__link-icon">
          <component :is="SOCIAL_LINK_KIND_ICONS[link.kind]" />
        </el-icon>
        <span class="about-profile__link-name">{{ link.name }}</span>
      </a>
    </nav>

    <a v-if="email" class="about-profile__email" :href="`mailto:${email}`">
      {{ email }}
    </a>
  </aside>
</template>

<style scoped>
.about-profile {
  position: sticky;
  top: 96px;
  display: flex;
  flex-direction: column;
  gap: var(--space-4);
}

.about-profile__avatar {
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

.about-profile__avatar img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.about-profile__avatar-text {
  font-size: var(--font-size-h1);
  font-weight: 700;
  color: var(--color-text-placeholder);
}

.about-profile__nickname {
  font-size: var(--font-size-h3);
  font-weight: 600;
  line-height: var(--line-height-h3);
  color: var(--color-text-primary);
}

.about-profile__links {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.about-profile__link {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  padding: var(--space-2);
  border-radius: var(--radius-md);
  color: var(--color-text-regular);
  font-size: var(--font-size-body);
  transition:
    color var(--duration-fast) var(--ease-standard),
    background-color var(--duration-fast) var(--ease-standard);
}

.about-profile__link:hover {
  background-color: var(--color-primary-light-9);
  color: var(--color-primary);
}

.about-profile__link-icon {
  flex-shrink: 0;
  font-size: 16px;
}

.about-profile__email {
  font-size: var(--font-size-body);
  color: var(--color-text-regular);
  word-break: break-all;
}

.about-profile__email:hover {
  color: var(--color-primary);
}

@media (max-width: 767px) {
  .about-profile {
    position: static;
    align-items: center;
    text-align: center;
  }

  /* 移动端社交链接改横向图标排布 */
  .about-profile__links {
    flex-direction: row;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--space-2);
  }

  .about-profile__link {
    padding: var(--space-2);
  }

  .about-profile__link-name {
    display: none;
  }
}
</style>
