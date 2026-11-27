<script setup lang="ts">
/**
 * 后台页头：标题 + 描述 + 右侧操作区
 */

withDefaults(
  defineProps<{
    title: string
    desc?: string
    /** 角标提示，如「有未发布的修改」 */
    badge?: string
  }>(),
  {
    desc: '',
    badge: '',
  },
)
</script>

<template>
  <header class="page-header">
    <div class="page-header__main">
      <div class="page-header__title-row">
        <h1 class="page-header__title">{{ title }}</h1>
        <el-tag v-if="badge" type="warning" effect="light" round size="small">
          {{ badge }}
        </el-tag>
      </div>
      <p v-if="desc" class="page-header__desc">{{ desc }}</p>
    </div>

    <div v-if="$slots.actions" class="page-header__actions">
      <slot name="actions" />
    </div>
  </header>
</template>

<style scoped>
.page-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: var(--space-4);
  flex-wrap: wrap;
}

.page-header__title-row {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.page-header__title {
  font-size: var(--font-size-h1);
  font-weight: 600;
  line-height: 36px;
}

.page-header__desc {
  margin-top: var(--space-1);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.page-header__actions {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

@media (max-width: 767px) {
  .page-header {
    flex-direction: column;
  }

  .page-header__actions {
    width: 100%;
  }
}
</style>
