<script setup lang="ts">
/**
 * 500 / 网络异常兜底页（O-04）
 *
 * ⚠️ 不展示原始错误堆栈、请求 ID 或后端报文，防止泄露内部信息。
 */
function reload(): void {
  window.location.reload()
}
</script>

<template>
  <div class="server-error front-scope">
    <div class="server-error__inner">
      <span class="server-error__code">500</span>
      <h1 class="server-error__title">服务暂时不可用</h1>
      <p class="server-error__desc">我们遇到了一点问题，请稍后重试或返回首页。</p>
      <div class="server-error__actions">
        <el-button type="primary" @click="reload">重新加载</el-button>
        <RouterLink to="/" class="server-error__link">返回首页</RouterLink>
      </div>
    </div>
  </div>
</template>

<style scoped>
.server-error {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 100vh;
  padding: var(--space-6) var(--space-5);
  background-color: var(--color-bg-base);
}

.server-error__inner {
  display: flex;
  flex-direction: column;
  align-items: center;
  text-align: center;
  max-width: 420px;
}

.server-error__code {
  font-size: var(--font-size-display);
  font-weight: 700;
  line-height: 40px;
  color: var(--color-primary);
}

.server-error__title {
  margin-top: var(--space-4);
  font-size: var(--font-size-h1);
  font-weight: 600;
  line-height: 36px;
}

.server-error__desc {
  margin-top: var(--space-3);
  font-size: var(--font-size-body-lg);
  line-height: 28px;
  color: var(--color-text-regular);
}

.server-error__actions {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-3);
  margin-top: var(--space-5);
}

.server-error__link {
  font-size: var(--font-size-body-lg);
  color: var(--color-primary);
}

@media (max-width: 767px) {
  .server-error__actions {
    flex-direction: column;
    width: 100%;
  }
}
</style>
