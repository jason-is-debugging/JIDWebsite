<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useSessionStore } from '@/stores/session'
import { useMediaQuery } from '@/composables/useMediaQuery'

/**
 * 后台顶栏：面包屑 / 用户信息 / 登出
 */

const emit = defineEmits<{
  /** 移动端汉堡按钮点击 */
  toggleMenu: []
}>()

const route = useRoute()
const router = useRouter()
const sessionStore = useSessionStore()

const isMobile = useMediaQuery('(max-width: 767px)')

/** 登出中，避免重复点击 */
const loggingOut = ref(false)

/** 当前页名 —— 移动端面包屑折叠为当前页名 */
const currentTitle = computed(() => (route.meta.title as string) || '后台')

/**
 * 登出
 * 必须调后端接口使会话失效；接口失败也要清本地状态并跳转
 */
async function handleLogout(): Promise<void> {
  if (loggingOut.value) return
  loggingOut.value = true
  try {
    await sessionStore.logout()
  } finally {
    loggingOut.value = false
    await router.replace('/admin/login')
  }
}
</script>

<template>
  <header class="admin-header">
    <button
      v-if="isMobile"
      type="button"
      class="admin-header__hamburger"
      aria-label="打开菜单"
      @click="emit('toggleMenu')"
    >
      <el-icon><Fold /></el-icon>
    </button>

    <!-- 面包屑 -->
    <div class="admin-header__breadcrumb">
      <span class="admin-header__crumb-root">后台</span>
      <span v-if="!isMobile" class="admin-header__crumb-sep">/</span>
      <span class="admin-header__crumb-current">{{ currentTitle }}</span>
    </div>

    <div class="admin-header__actions">
      <span v-if="sessionStore.admin" class="admin-header__user">
        <el-icon><User /></el-icon>
        <span class="admin-header__username">{{ sessionStore.admin.username }}</span>
      </span>

      <el-divider direction="vertical" />

      <el-button
        text
        :loading="loggingOut"
        class="admin-header__logout"
        @click="handleLogout"
      >
        登出
      </el-button>
    </div>
  </header>
</template>

<style scoped>
.admin-header {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  height: var(--layout-admin-header-height);
  padding: 0 var(--space-5);
  flex-shrink: 0;
  background-color: var(--color-bg-surface);
  border-bottom: 1px solid var(--color-border-light);
}

.admin-header__hamburger {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 44px;
  height: 44px;
  margin-left: calc(var(--space-3) * -1);
  border: none;
  background: transparent;
  font-size: 20px;
  color: var(--color-text-primary);
  cursor: pointer;
}

.admin-header__breadcrumb {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--font-size-caption);
  min-width: 0;
}

.admin-header__crumb-root {
  color: var(--color-text-secondary);
}

.admin-header__crumb-sep {
  color: var(--color-text-placeholder);
}

.admin-header__crumb-current {
  color: var(--color-primary);
}

.admin-header__actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  margin-left: auto;
}

.admin-header__user {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--font-size-caption);
  color: var(--color-text-regular);
}

.admin-header__logout {
  font-size: var(--font-size-caption);
}

@media (max-width: 767px) {
  .admin-header {
    padding: 0 var(--space-4);
  }

  .admin-header__username {
    display: none;
  }
}
</style>
