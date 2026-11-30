<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { useSiteConfigStore } from '@/stores/siteConfig'
import { useSetupStore } from '@/stores/setup'
import { initialOf } from '@/utils/format'
import { useMediaQuery } from '@/composables/useMediaQuery'

/**
 * 前台顶部导航
 * 桌面端横向菜单，移动端收进右侧抽屉
 */

const route = useRoute()
const siteConfigStore = useSiteConfigStore()
const setupStore = useSetupStore()

const isMobile = useMediaQuery('(max-width: 767px)')

/** 抽屉开合状态 */
const drawerOpen = ref(false)

const siteName = computed(() => siteConfigStore.config?.siteName || siteConfigStore.siteName)
const logoUrl = computed(() => siteConfigStore.config?.logoUrl ?? null)
const siteInitial = computed(() => initialOf(siteName.value))

/**
 * 「初始化站点」入口的显示条件
 *
 * 三态要分开看（审计 G-10）：
 * - 还在查（status 为 null 且没失败）→ **不显示**，避免闪一下再消失
 * - 查到了且 webSetupAvailable === true → 显示
 * - 查失败 → 显示，站点可能真的没初始化
 * - webSetupAvailable === false → 入口永久不渲染
 */
const showSetupEntry = computed(() => setupStore.showSetupEntry)

/** 路由变化后关闭抽屉 */
watch(
  () => route.fullPath,
  () => {
    drawerOpen.value = false
  },
)

/** 抽屉打开时锁定 body 滚动 */
watch(drawerOpen, (open) => {
  document.body.style.overflow = open ? 'hidden' : ''
})

const navItems = [
  { name: 'front-home-index', title: '首页', path: '/' },
  { name: 'front-blog', title: '博客', path: '/blog' },
  { name: 'front-drive', title: '网盘', path: '/drive' },
  { name: 'front-about', title: '关于', path: '/about' },
]

/** 当前激活的菜单项路径 */
const activePath = computed(() => {
  const current = route.path
  if (current === '/') return '/'
  return navItems.find((item) => item.path !== '/' && current.startsWith(item.path))?.path ?? ''
})
</script>

<template>
  <header class="front-nav">
    <div class="front-nav__inner">
      <!-- 移动端汉堡按钮 -->
      <button
        v-if="isMobile"
        type="button"
        class="front-nav__hamburger"
        aria-label="打开菜单"
        @click="drawerOpen = true"
      >
        <el-icon><Fold /></el-icon>
      </button>

      <!-- 桌面端 Logo -->
      <RouterLink to="/" class="front-nav__brand">
        <img v-if="logoUrl" :src="logoUrl" :alt="siteName" class="front-nav__logo" />
        <span v-else class="front-nav__logo front-nav__logo--text">{{ siteInitial }}</span>
        <span class="front-nav__name">{{ siteName }}</span>
      </RouterLink>

      <!-- 桌面端菜单 -->
      <nav v-if="!isMobile" class="front-nav__menu" aria-label="主导航">
        <RouterLink
          v-for="item in navItems"
          :key="item.path"
          :to="item.path"
          class="front-nav__link"
          :class="{ 'front-nav__link--active': activePath === item.path }"
        >
          {{ item.title }}
        </RouterLink>
      </nav>

      <!-- 右侧入口 -->
      <div class="front-nav__actions">
        <!--
          ⚠️ **搜索入口指向搜索页** —— 搜索页没有 `q` 参数时会重定向回列表页，
             所以点进来看到的是博客列表（不算坏），但用户预期是搜索框。
             这里给的是「带空关键词跳列表」的语义，等 UI 稿确认是否要做成弹窗。
        -->
        <RouterLink to="/blog/search" class="front-nav__search" aria-label="搜索文章">
          <el-icon><Search /></el-icon>
          <span v-if="!isMobile">搜索</span>
        </RouterLink>

        <RouterLink v-if="showSetupEntry" to="/admin/setup" class="front-nav__setup">
          初始化站点
        </RouterLink>
        <RouterLink v-else-if="!isMobile" to="/admin/login" class="front-nav__admin">
          <el-icon><Setting /></el-icon>
          <span>后台</span>
        </RouterLink>
      </div>
    </div>

    <!-- 移动端抽屉 -->
    <el-drawer
      v-model="drawerOpen"
      direction="rtl"
      :size="280"
      :with-header="false"
      class="front-nav__drawer"
    >
      <nav class="front-nav__drawer-menu" aria-label="移动端导航">
        <RouterLink
          v-for="item in navItems"
          :key="item.path"
          :to="item.path"
          class="front-nav__drawer-link"
          :class="{ 'front-nav__drawer-link--active': activePath === item.path }"
        >
          {{ item.title }}
        </RouterLink>

        <div class="front-nav__drawer-divider" />

        <RouterLink v-if="showSetupEntry" to="/admin/setup" class="front-nav__drawer-link">
          初始化站点
        </RouterLink>
        <RouterLink v-else to="/admin/login" class="front-nav__drawer-link">
          后台
        </RouterLink>
      </nav>
    </el-drawer>
  </header>
</template>

<style scoped>
.front-nav {
  position: sticky;
  top: 0;
  z-index: 100;
  background-color: rgba(255, 255, 255, 0.88);
  backdrop-filter: blur(12px);
  border-bottom: 1px solid var(--color-border-light);
}

.front-nav__inner {
  display: flex;
  align-items: center;
  gap: var(--space-5);
  width: 100%;
  max-width: var(--layout-content-max);
  height: var(--layout-header-height);
  margin: 0 auto;
  padding: 0 var(--space-5);
}

.front-nav__hamburger {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 44px;
  height: 44px;
  margin-left: calc(var(--space-4) * -1);
  border: none;
  background: transparent;
  font-size: 20px;
  color: var(--color-text-primary);
  cursor: pointer;
}

.front-nav__brand {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  flex-shrink: 0;
  color: var(--color-text-primary);
}

.front-nav__logo {
  width: 24px;
  height: 24px;
  border-radius: var(--radius-sm);
  object-fit: cover;
}

.front-nav__logo--text {
  display: flex;
  align-items: center;
  justify-content: center;
  background-color: var(--color-primary);
  color: var(--color-text-inverse);
  font-size: var(--font-size-caption);
  font-weight: 700;
}

.front-nav__name {
  font-size: var(--font-size-body);
  font-weight: 600;
}

.front-nav__menu {
  display: flex;
  align-items: center;
  gap: var(--space-5);
  margin-left: var(--space-4);
}

.front-nav__link {
  position: relative;
  padding: var(--space-2) 0;
  font-size: var(--font-size-body);
  color: var(--color-text-regular);
  transition: color var(--duration-fast) var(--ease-standard);
}

.front-nav__link:hover {
  color: var(--color-primary);
}

/* 当前页主色 + 底部 2px 主色下划线 */
.front-nav__link--active {
  color: var(--color-primary);
  font-weight: 500;
}

.front-nav__link--active::after {
  content: '';
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  height: 2px;
  background-color: var(--color-primary);
  border-radius: var(--radius-sm);
}.front-nav__actions {
  margin-left: auto;
}

.front-nav__search {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  height: 40px;
  padding: 0 var(--space-3);
  border-radius: var(--radius-md);
  color: var(--color-text-secondary);
  font-size: var(--font-size-caption);
  text-decoration: none;
  transition: color var(--duration-fast) var(--ease-standard);
}

.front-nav__search:hover {
  color: var(--color-primary);
}

.front-nav__search:focus-visible {
  outline: 2px solid var(--color-primary);
  outline-offset: 2px;
}

.front-nav__setup {
  display: inline-flex;
  align-items: center;
  height: 40px;
  padding: 0 var(--space-4);
  border-radius: var(--radius-md);
  background-color: var(--color-primary);
  color: var(--color-text-inverse);
  font-size: var(--font-size-body);
  font-weight: 500;
}

.front-nav__setup:hover {
  background-color: var(--color-primary-hover);
  color: var(--color-text-inverse);
}

.front-nav__admin {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  height: 40px;
  padding: 0 var(--space-3);
  border: 1px solid var(--color-border);
  border-radius: var(--radius-md);
  color: var(--color-text-regular);
  font-size: var(--font-size-body);
  transition:
    color var(--duration-fast) var(--ease-standard),
    border-color var(--duration-fast) var(--ease-standard);
}

.front-nav__admin:hover {
  border-color: var(--color-primary-light-7);
  color: var(--color-primary);
}

.front-nav__drawer-menu {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  padding: var(--space-4);
}

.front-nav__drawer-link {
  padding: var(--space-3) var(--space-4);
  border-radius: var(--radius-md);
  color: var(--color-text-regular);
  font-size: var(--font-size-body-lg);
}

.front-nav__drawer-link--active {
  background-color: var(--color-primary-light-9);
  color: var(--color-primary);
  font-weight: 500;
}

.front-nav__drawer-divider {
  height: 1px;
  margin: var(--space-3) 0;
  background-color: var(--color-border-lighter);
}

@media (max-width: 767px) {
  .front-nav__inner {
    position: relative;
    justify-content: center;
    height: 56px;
    padding: 0 var(--space-4);
  }

  .front-nav__hamburger {
    position: absolute;
    left: var(--space-4);
    margin-left: 0;
  }

  .front-nav__actions {
    position: absolute;
    right: var(--space-4);
  }
}
</style>
