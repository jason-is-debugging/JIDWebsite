<script setup lang="ts">
import { computed } from 'vue'
import { getAdminMenu, groupAdminMenu } from '@/router/routes.admin'
import AdminMenuItem from '@/components/admin/AdminMenuItem.vue'

/**
 * 后台侧边菜单
 * 菜单数据由路由表的 meta.adminMenu 派生，不单独维护一份配置
 *
 * 界面设计 §3.6：侧边栏是「分组标题 + 菜单项」结构，分组为 博客 / 网盘 / 外观与内容
 */

const props = defineProps<{
  /** 折叠态（平板图标条） */
  collapsed: boolean
}>()

const emit = defineEmits<{
  /** 折叠按钮点击 */
  toggle: []
}>()

/** 按 group 分组后的菜单 */
const groups = computed(() => groupAdminMenu(getAdminMenu()))
</script>

<template>
  <aside class="admin-sidebar">
    <div class="admin-sidebar__brand">
      <span class="admin-sidebar__logo">J</span>
      <span v-if="!props.collapsed" class="admin-sidebar__brand-text">JID 后台</span>
    </div>

    <nav class="admin-sidebar__menu" aria-label="后台菜单">
      <div v-for="group in groups" :key="group.title" class="admin-sidebar__group">
        <!-- 分组标题：折叠态下不显示 -->
        <p v-if="group.title && !props.collapsed" class="admin-sidebar__group-title">
          {{ group.title }}
        </p>
        <AdminMenuItem
          v-for="item in group.items"
          :key="item.title"
          :to="item.path"
          :title="item.title"
          :icon="item.icon"
          :disabled="item.disabled"
          :collapsed="props.collapsed"
        />
      </div>
    </nav>

    <div class="admin-sidebar__footer">
      <button
        v-if="!props.collapsed"
        type="button"
        class="admin-sidebar__collapse"
        aria-label="收起侧边栏"
        @click="emit('toggle')"
      >
        <el-icon><Fold /></el-icon>
        <span>收起</span>
      </button>
      <button
        v-else
        type="button"
        class="admin-sidebar__collapse"
        aria-label="展开侧边栏"
        @click="emit('toggle')"
      >
        <el-icon><Expand /></el-icon>
      </button>

      <a v-if="!props.collapsed" href="/" class="admin-sidebar__site-link" target="_blank">
        查看站点
        <el-icon><TopRight /></el-icon>
      </a>
    </div>
  </aside>
</template>

<style scoped>
.admin-sidebar {
  display: flex;
  flex-direction: column;
  height: 100vh;
  position: sticky;
  top: 0;
  background-color: var(--color-bg-subtle);
  border-right: 1px solid var(--color-border-lighter);
}

.admin-sidebar__brand {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  height: var(--layout-admin-header-height);
  padding: 0 var(--space-4);
  flex-shrink: 0;
}

.admin-sidebar__logo {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  flex-shrink: 0;
  border-radius: var(--radius-sm);
  background-color: var(--color-primary);
  color: var(--color-text-inverse);
  font-size: var(--font-size-caption);
  font-weight: 700;
}

.admin-sidebar__brand-text {
  font-size: var(--font-size-body-lg);
  font-weight: 600;
  color: var(--color-text-primary);
  white-space: nowrap;
}

.admin-sidebar__menu {
  flex: 1;
  overflow-y: auto;
  padding: var(--space-2) var(--space-2);
}

/* 分组之间的间隔 */
.admin-sidebar__group + .admin-sidebar__group {
  margin-top: var(--space-3);
}

/* 分组标题：12px 灰字 */
.admin-sidebar__group-title {
  padding: var(--space-2) var(--space-3) var(--space-1);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.admin-sidebar__footer {
  flex-shrink: 0;
  padding: var(--space-3) var(--space-3);
  border-top: 1px solid var(--color-border-lighter);
}

.admin-sidebar__collapse {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-2);
  width: 100%;
  height: 32px;
  border: none;
  border-radius: var(--radius-md);
  background-color: transparent;
  color: var(--color-text-secondary);
  font-size: var(--font-size-caption);
  cursor: pointer;
}

.admin-sidebar__collapse:hover {
  background-color: var(--color-bg-base);
  color: var(--color-text-primary);
}

.admin-sidebar__site-link {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-1);
  margin-top: var(--space-2);
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.admin-sidebar__site-link:hover {
  color: var(--color-primary);
}
</style>
