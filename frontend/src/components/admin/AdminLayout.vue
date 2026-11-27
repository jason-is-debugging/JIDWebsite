<script setup lang="ts">
import { ref } from 'vue'
import AdminSidebar from '@/components/admin/AdminSidebar.vue'
import AdminHeader from '@/components/admin/AdminHeader.vue'
import { useMediaQuery } from '@/composables/useMediaQuery'

/**
 * 后台骨架：侧边菜单 + 顶栏 + 内容区
 */

const isMobile = useMediaQuery('(max-width: 767px)')
const isTablet = useMediaQuery('(min-width: 768px) and (max-width: 1279px)')

/** 平板下侧边栏收为图标条 */
const collapsed = ref(isTablet.value)

/** 移动端抽屉开合 */
const drawerOpen = ref(false)

function toggleCollapsed(): void {
  collapsed.value = !collapsed.value
}
</script>

<template>
  <div class="admin-shell admin-scope">
    <!-- 桌面 / 平板：常驻侧边栏 -->
    <aside
      v-if="!isMobile"
      class="admin-sidebar-slot"
      :class="{ 'admin-sidebar-slot--collapsed': collapsed }"
    >
      <AdminSidebar :collapsed="collapsed" @toggle="toggleCollapsed" />
    </aside>

    <!-- 移动端：抽屉侧边栏 -->
    <el-drawer
      v-model="drawerOpen"
      direction="ltr"
      :size="280"
      :with-header="false"
      class="admin-drawer"
    >
      <AdminSidebar :collapsed="false" @toggle="drawerOpen = false" />
    </el-drawer>

    <div class="admin-body">
      <AdminHeader @toggle-menu="drawerOpen = true" />
      <main class="admin-content">
        <RouterView />
      </main>
    </div>
  </div>
</template>

<style scoped>
.admin-shell {
  display: flex;
  min-height: 100vh;
  background-color: var(--color-bg-base);
}

.admin-sidebar-slot {
  flex-shrink: 0;
  width: var(--layout-sidebar-width);
  transition: width var(--duration-base) var(--ease-standard);
}

.admin-sidebar-slot--collapsed {
  width: var(--layout-sidebar-collapsed-width);
}

.admin-body {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}

.admin-content {
  flex: 1;
  min-width: 0;
  padding: var(--space-5);
}

@media (max-width: 767px) {
  .admin-content {
    padding: var(--space-4);
  }
}
</style>
