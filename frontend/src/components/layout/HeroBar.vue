<script setup lang="ts">
import { computed } from 'vue'
import type { PublicSiteConfig } from '@/types/siteConfig'
import { initialOf, truncate } from '@/utils/format'

/**
 * Hero Bar —— 首页头图
 * 头像、站点名、Slogan、装饰背景
 */

const props = withDefaults(
  defineProps<{
    /** 已发布站点配置 */
    config: PublicSiteConfig | null
    /** 加载中时显示骨架 */
    loading?: boolean
  }>(),
  { loading: false },
)

const siteName = computed(() => props.config?.site_name || '我的站点')
const slogan = computed(() => {
  const raw = props.config?.slogan
  if (!raw) return ''
  // 设计要求 Slogan 最多 60 字，超出部分省略
  return truncate(raw, 60)
})
const avatarUrl = computed(() => props.config?.avatar_url ?? null)
const siteInitial = computed(() => initialOf(siteName.value))
</script>

<template>
  <section class="hero-bar">
    <div class="hero-bar__container">
      <div v-if="loading" class="hero-bar__skeleton">
        <span class="hero-bar__skeleton-avatar" />
        <span class="hero-bar__skeleton-line hero-bar__skeleton-line--title" />
        <span class="hero-bar__skeleton-line" />
      </div>

      <template v-else>
        <div class="hero-bar__text">
          <h1 class="hero-bar__title">{{ siteName }}</h1>
          <p v-if="slogan" class="hero-bar__slogan">{{ slogan }}</p>

          <div class="hero-bar__actions">
            <RouterLink to="/blog" class="hero-bar__button hero-bar__button--primary">
              浏览文章
            </RouterLink>
            <RouterLink to="/drive" class="hero-bar__button hero-bar__button--ghost">
              进入网盘
            </RouterLink>
          </div>
        </div>

        <div class="hero-bar__avatar">
          <img v-if="avatarUrl" :src="avatarUrl" :alt="siteName" class="hero-bar__avatar-img" />
          <span v-else class="hero-bar__avatar-text">{{ siteInitial }}</span>
        </div>
      </template>
    </div>
  </section>
</template>

<style scoped>
.hero-bar {
  /*
   * 装饰背景：靛蓝 → 青的极淡线性渐变 + 24px 网格线
   * 强调色纪律：这是全站唯一允许较多使用强调色的地方
   */
  background-image:
    linear-gradient(135deg, #eeecfd 0%, #e8f0f2 100%),
    repeating-linear-gradient(
      0deg,
      rgba(79, 70, 229, 0.06) 0px,
      rgba(79, 70, 229, 0.06) 1px,
      transparent 1px,
      transparent 24px
    ),
    repeating-linear-gradient(
      90deg,
      rgba(79, 70, 229, 0.06) 0px,
      rgba(79, 70, 229, 0.06) 1px,
      transparent 1px,
      transparent 24px
    );
  border-bottom: 1px solid var(--color-border-lighter);
}

.hero-bar__container {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-7);
  width: 100%;
  max-width: var(--layout-content-max);
  min-height: 340px;
  margin: 0 auto;
  padding: var(--space-7) var(--space-5);
}

.hero-bar__title {
  font-size: var(--font-size-display);
  font-weight: 700;
  line-height: 40px;
  color: var(--color-text-primary);
}

.hero-bar__slogan {
  margin-top: var(--space-3);
  max-width: 480px;
  font-size: var(--font-size-body-lg);
  line-height: 28px;
  color: var(--color-text-regular);
}

.hero-bar__actions {
  display: flex;
  gap: var(--space-3);
  margin-top: var(--space-5);
}

.hero-bar__button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 40px;
  padding: 0 var(--space-5);
  border-radius: var(--radius-md);
  font-size: var(--font-size-body-lg);
  transition:
    background-color var(--duration-fast) var(--ease-standard),
    border-color var(--duration-fast) var(--ease-standard);
}

.hero-bar__button--primary {
  background-color: var(--color-primary);
  color: var(--color-text-inverse);
}

.hero-bar__button--primary:hover {
  background-color: var(--color-primary-hover);
  color: var(--color-text-inverse);
}

.hero-bar__button--ghost {
  border: 1px solid var(--color-border);
  background-color: var(--color-bg-surface);
  color: var(--color-text-regular);
}

.hero-bar__button--ghost:hover {
  border-color: var(--color-primary-light-7);
  color: var(--color-primary);
}

.hero-bar__avatar {
  display: flex;
  align-items: center;
  justify-content: center;
  flex-shrink: 0;
  width: 160px;
  height: 160px;
  border: 4px solid var(--color-bg-surface);
  border-radius: 50%;
  background-color: var(--color-bg-subtle);
  box-shadow: var(--shadow-2);
  overflow: hidden;
}

.hero-bar__avatar-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.hero-bar__avatar-text {
  font-size: var(--font-size-display);
  font-weight: 700;
  color: var(--color-text-placeholder);
}

/* 骨架 */
.hero-bar__skeleton {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  width: 100%;
}

.hero-bar__skeleton-avatar {
  display: none;
}

.hero-bar__skeleton-line {
  display: block;
  width: 320px;
  height: 12px;
  border-radius: var(--radius-sm);
  background-color: rgba(255, 255, 255, 0.6);
}

.hero-bar__skeleton-line--title {
  width: 240px;
  height: 32px;
}

@media (max-width: 767px) {
  .hero-bar__container {
    flex-direction: column;
    justify-content: center;
    text-align: center;
    min-height: 240px;
    padding: var(--space-6) var(--space-4);
    gap: var(--space-4);
  }

  .hero-bar__avatar {
    width: 96px;
    height: 96px;
  }

  .hero-bar__title {
    font-size: 26px;
    line-height: 34px;
  }

  .hero-bar__slogan {
    font-size: 15px;
    line-height: 24px;
  }

  .hero-bar__actions {
    flex-direction: column;
    width: 100%;
  }

  .hero-bar__button {
    width: 100%;
  }
}
</style>
