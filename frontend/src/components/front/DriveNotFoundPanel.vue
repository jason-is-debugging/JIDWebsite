<script setup lang="ts">
/**
 * 访客 404 反馈面板 —— UI 设计 §3.6
 *
 * ⚠️ **文案必须中性**。后端对私有资源返回 404 + 30002，
 *    「不存在」与「不可见」对访客完全不可区分：
 *    - 不能显示「权限不足」—— 那等于承认资源存在
 *    - 不能显示「403 Forbidden」
 *    - 不能显示原始报错与错误码 —— 那是给开发看的
 *
 *    「它可能已被移动或改名，也可能从未公开过。」把两种解释都列为**可能性**，
 *    不承诺任何一种。
 *
 * ⚠️ **原地渲染**，不跳全站 404 页 —— 跳走会丢掉用户的目录上下文。
 */
defineProps<{
  /** 是否显示 */
  visible: boolean
}>()

const emit = defineEmits<{
  /** 返回网盘根目录 */
  home: []
  /** 返回上一级 */
  back: []
}>()
</script>

<template>
  <div v-if="visible" class="drive-not-found">
    <div class="drive-not-found__icon" aria-hidden="true">
      <el-icon><CircleClose /></el-icon>
    </div>
    <h2 class="drive-not-found__title">找不到这个文件</h2>
    <p class="drive-not-found__desc">
      它可能已被移动或改名，也可能从未公开过。<br />
      如果你确信它应该在这里，请联系站点作者。
    </p>
    <div class="drive-not-found__actions">
      <el-button type="primary" @click="emit('home')">返回网盘首页</el-button>
      <el-button @click="emit('back')">返回上一级</el-button>
    </div>
  </div>
</template>

<style scoped>
.drive-not-found {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: var(--space-3);
  padding: var(--space-8) var(--space-4);
  text-align: center;
}

.drive-not-found__icon {
  display: grid;
  place-items: center;
  width: 48px;
  height: 48px;
  margin-bottom: var(--space-2);
  border-radius: 50%;
  background-color: var(--color-bg-subtle);
  color: var(--color-text-placeholder);
  font-size: 22px;
}

.drive-not-found__title {
  font-size: var(--font-size-h3);
  font-weight: 600;
  line-height: var(--line-height-h3);
  color: var(--color-text-primary);
}

.drive-not-found__desc {
  max-width: 420px;
  font-size: var(--font-size-body-lg);
  line-height: var(--line-height-body-lg);
  color: var(--color-text-secondary);
}

.drive-not-found__actions {
  display: flex;
  gap: var(--space-3);
  margin-top: var(--space-3);
}

@media (max-width: 767px) {
  .drive-not-found__icon {
    width: 40px;
    height: 40px;
    font-size: 18px;
  }

  .drive-not-found__actions {
    flex-direction: column;
    width: 100%;
    max-width: 280px;
  }

  .drive-not-found__actions :deep(.el-button) {
    width: 100%;
    margin-left: 0;
  }
}
</style>
