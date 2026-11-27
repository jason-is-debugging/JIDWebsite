<script setup lang="ts">
/**
 * 404 页：友好提示 + 返回首页 + 常用入口
 * 不依赖站点配置，加载慢也不影响它渲染；不显示页脚
 */
</script>

<template>
  <div class="not-found front-scope">
    <div class="not-found__inner">
      <div class="not-found__code-row">
        <el-icon class="not-found__icon"><UserFilled /></el-icon>
        <span class="not-found__code">404</span>
      </div>

      <h1 class="not-found__title">这个页面走丢了</h1>
      <p class="not-found__desc">你要找的内容可能已被移动或删除。</p>

      <div class="not-found__actions">
        <RouterLink to="/" class="not-found__button not-found__button--primary">返回首页</RouterLink>
        <RouterLink to="/blog" class="not-found__button not-found__button--text">浏览文章</RouterLink>
        <RouterLink to="/about" class="not-found__button not-found__button--text">关于我</RouterLink>
      </div>
    </div>
  </div>
</template>

<style scoped>
.not-found {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 100vh;
  padding: var(--space-6) var(--space-5);
  background-color: var(--color-bg-base);
}

.not-found__inner {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  max-width: 420px;
}

.not-found__code-row {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.not-found__icon {
  font-size: 48px;
  color: var(--color-text-placeholder);
}

.not-found__code {
  font-size: var(--font-size-display);
  font-weight: 700;
  line-height: 40px;
  color: var(--color-primary);
}

.not-found__title {
  margin-top: var(--space-4);
  font-size: var(--font-size-h1);
  font-weight: 600;
  line-height: 36px;
}

.not-found__desc {
  margin-top: var(--space-3);
  font-size: var(--font-size-body-lg);
  line-height: 28px;
  color: var(--color-text-regular);
}

.not-found__actions {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-3);
  margin-top: var(--space-5);
}

.not-found__button {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 40px;
  padding: 0 var(--space-5);
  border-radius: var(--radius-md);
  font-size: var(--font-size-body-lg);
}

.not-found__button--primary {
  background-color: var(--color-primary);
  color: var(--color-text-inverse);
}

.not-found__button--primary:hover {
  background-color: var(--color-primary-hover);
  color: var(--color-text-inverse);
}

.not-found__button--text {
  color: var(--color-text-regular);
}

.not-found__button--text:hover {
  color: var(--color-primary);
}

@media (max-width: 767px) {
  .not-found__actions {
    flex-direction: column;
    width: 100%;
    gap: var(--space-3);
  }

  .not-found__button {
    width: 100%;
  }
}
</style>
