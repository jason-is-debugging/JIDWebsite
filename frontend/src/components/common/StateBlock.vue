<script setup lang="ts">
/**
 * 加载 / 空 / 错误三态统一组件
 *
 * 全站所有列表 / 详情的三态出口，阶段二起的所有列表页都复用它
 */

withDefaults(
  defineProps<{
    /**
     * 三态之一，外加 'ready' 表示有数据
     *
     * 'ready' 时只渲染默认 slot —— 调用方数据到手后传 'ready'，
     * 不用再套一层 v-if，组件自己管三态切换
     */
    status: 'loading' | 'empty' | 'error' | 'ready'
    /** 空态 / 错误态的补充说明 */
    message?: string
    /** 骨架行数 */
    loading?: number
    /** 错误态标题 */
    errorTitle?: string
    /** 空态标题 */
    emptyTitle?: string
  }>(),
  {
    message: '',
    loading: 3,
    errorTitle: '加载失败',
    emptyTitle: '这里还没有内容',
  },
)

const emit = defineEmits<{
  /** 错误态「重试」按钮点击，由页面自己决定怎么重试 */
  retry: []
}>()
</script>

<template>
  <div class="state-block">
    <!-- 加载态：灰块骨架，不用 spinner -->
    <div v-if="status === 'loading'" class="state-block__skeleton">
      <span
        v-for="row in loading"
        :key="row"
        class="state-block__skeleton-row"
        :class="{ 'state-block__skeleton-row--short': row % 3 === 0 }"
      />
    </div>

    <!-- 空态与错误态在同一位置、同一高度，切换时页面不跳动 -->
    <div v-else-if="status === 'empty'" class="state-block__panel">
      <el-empty :description="emptyTitle" :image-size="48">
        <template v-if="$slots.empty">
          <slot name="empty" />
        </template>
        <p v-else-if="message" class="state-block__message">{{ message }}</p>
      </el-empty>
    </div>

    <div v-else-if="status === 'error'" class="state-block__panel">
      <el-result icon="error" :title="errorTitle" :sub-title="message">
        <template #extra>
          <slot name="error">
            <el-button type="primary" @click="emit('retry')">重新加载</el-button>
          </slot>
        </template>
      </el-result>
    </div>

    <!-- 有数据时的正常内容 -->
    <slot v-else />
  </div>
</template>

<style scoped>
.state-block {
  width: 100%;
}

.state-block__skeleton {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-4) 0;
}

.state-block__skeleton-row {
  display: block;
  height: 12px;
  border-radius: var(--radius-sm);
  background-color: var(--color-bg-subtle);
  animation: state-block-shimmer 1.2s linear infinite;
}

.state-block__skeleton-row--short {
  width: 60%;
}

.state-block__panel {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 240px;
  padding: var(--space-6) 0;
}

.state-block__message {
  margin-top: var(--space-2);
  font-size: var(--font-size-body);
  color: var(--color-text-secondary);
}

@keyframes state-block-shimmer {
  0% {
    opacity: 1;
  }
  50% {
    opacity: 0.55;
  }
  100% {
    opacity: 1;
  }
}
</style>
