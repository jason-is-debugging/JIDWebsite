<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'

/**
 * 单个后台菜单项
 * 置灰项不带路径，点击不跳转
 */

const props = withDefaults(
  defineProps<{
    /** 目标路径，空字符串表示置灰不可点 */
    to?: string
    title: string
    /** Element Plus 图标组件名 */
    icon?: string
    disabled?: boolean
    /** 折叠态（平板图标条） */
    collapsed?: boolean
  }>(),
  {
    to: '',
    icon: '',
    disabled: false,
    collapsed: false,
  },
)

const route = useRoute()

/** 激活态：当前路径以菜单路径开头 */
const isActive = computed(() => {
  if (!props.to) return false
  if (props.to === '/admin') return route.path === '/admin'
  return route.path.startsWith(props.to)
})
</script>

<template>
  <RouterLink
    v-if="to && !disabled"
    :to="to"
    class="admin-menu-item"
    :class="{ 'admin-menu-item--active': isActive }"
    :title="collapsed ? title : undefined"
  >
    <el-icon v-if="icon" class="admin-menu-item__icon">
      <component :is="icon" />
    </el-icon>
    <span v-if="!collapsed" class="admin-menu-item__text">{{ title }}</span>
  </RouterLink>

  <span
    v-else
    class="admin-menu-item admin-menu-item--disabled"
    :title="collapsed ? title : undefined"
  >
    <el-icon v-if="icon" class="admin-menu-item__icon">
      <component :is="icon" />
    </el-icon>
    <span v-if="!collapsed" class="admin-menu-item__text">{{ title }}</span>
  </span>
</template>

<style scoped>
.admin-menu-item {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  height: 40px;
  padding: 0 var(--space-3);
  border-radius: var(--radius-md);
  color: var(--color-text-regular);
  font-size: var(--font-size-body);
  transition:
    background-color var(--duration-fast) var(--ease-standard),
    color var(--duration-fast) var(--ease-standard);
}

.admin-menu-item:hover {
  background-color: var(--color-bg-base);
  color: var(--color-text-primary);
}

/* 选中态：浅主色底 + 左侧 3px 主色竖条（设计稿 P13） */
.admin-menu-item--active {
  position: relative;
  background-color: var(--color-primary-light-9);
  color: var(--color-primary);
  font-weight: 500;
}

.admin-menu-item--active::before {
  content: '';
  position: absolute;
  left: 0;
  top: 0;
  bottom: 0;
  width: 3px;
  border-radius: 0 var(--radius-sm) var(--radius-sm) 0;
  background-color: var(--color-primary);
}

.admin-menu-item--active:hover {
  background-color: var(--color-primary-light-9);
  color: var(--color-primary);
}

.admin-menu-item--disabled {
  color: var(--color-text-placeholder);
  cursor: not-allowed;
}

.admin-menu-item--disabled:hover {
  background-color: transparent;
  color: var(--color-text-placeholder);
}

.admin-menu-item__icon {
  flex-shrink: 0;
  font-size: 16px;
}

.admin-menu-item__text {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>
