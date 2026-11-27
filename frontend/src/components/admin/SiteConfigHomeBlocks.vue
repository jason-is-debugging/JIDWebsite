<script setup lang="ts">
/**
 * 首页区块开关与展示条数
 *
 * 开关关掉时对应的条数输入禁用 —— 关了就不显示，
 * 条数留着也没意义，但仍需保持合法值（契约要求）。
 */

const props = defineProps<{
  /** 是否显示最新文章区块 */
  showBlog: boolean
  /** 文章展示条数 */
  blogCount: number
  /** 是否显示最新文件区块 */
  showDrive: boolean
  /** 文件展示条数 */
  driveCount: number
}>()

const emit = defineEmits<{
  'update:showBlog': [value: boolean]
  'update:blogCount': [value: number]
  'update:showDrive': [value: boolean]
  'update:driveCount': [value: number]
}>()
</script>

<template>
  <section class="site-config-home-blocks">
    <h2 class="site-config-home-blocks__group-title">首页区块</h2>
    <p class="site-config-home-blocks__group-desc">控制首页展示哪些聚合区块，展示多少条。</p>

    <div class="site-config-home-blocks__fields">
      <el-form-item label="显示最新文章区块">
        <el-switch
          :model-value="props.showBlog"
          @update:model-value="(v: boolean) => emit('update:showBlog', v)"
        />
      </el-form-item>

      <el-form-item label="文章展示条数">
        <el-input-number
          :model-value="props.blogCount"
          :min="1"
          :max="20"
          :disabled="!props.showBlog"
          @update:model-value="(v: number | undefined) => emit('update:blogCount', v ?? 1)"
        />
      </el-form-item>

      <el-form-item label="显示最新文件区块">
        <el-switch
          :model-value="props.showDrive"
          @update:model-value="(v: boolean) => emit('update:showDrive', v)"
        />
      </el-form-item>

      <el-form-item label="文件展示条数">
        <el-input-number
          :model-value="props.driveCount"
          :min="1"
          :max="20"
          :disabled="!props.showDrive"
          @update:model-value="(v: number | undefined) => emit('update:driveCount', v ?? 1)"
        />
      </el-form-item>
    </div>
  </section>
</template>

<style scoped>
.site-config-home-blocks {
  padding-bottom: var(--space-6);
  border-bottom: 1px solid var(--color-border-lighter);
}

.site-config-home-blocks__group-title {
  font-size: var(--font-size-h2);
  font-weight: 600;
  line-height: 32px;
}

.site-config-home-blocks__group-desc {
  margin: var(--space-1) 0 var(--space-5);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.site-config-home-blocks__fields {
  max-width: 640px;
}
</style>
