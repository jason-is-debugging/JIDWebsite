<script setup lang="ts">
import { RouterLink } from 'vue-router'

/**
 * 访客 404 面板
 *
 * ⚠️ **文案与「真的不存在」完全一致** —— 私有文章、草稿文章与
 *    真不存在的文章返回同样的 404，前端显示同样的文案。
 *    显示「权限不足」就泄露了资源的存在性（需求 F-17）。
 */

withDefaults(
  defineProps<{
    /** 是否显示 */
    visible?: boolean
  }>(),
  {
    visible: true,
  },
)
</script>

<template>
  <div v-if="visible" class="blog-not-found">
    <el-result icon="warning" title="文章不存在" sub-title="这篇文章可能已被移除，或者链接有误。">
      <template #extra>
        <RouterLink to="/blog">
          <el-button type="primary">返回博客</el-button>
        </RouterLink>
      </template>
    </el-result>
  </div>
</template>

<style scoped>
.blog-not-found {
  display: flex;
  align-items: center;
  justify-content: center;
  padding: var(--space-8) 0;
}
</style>
