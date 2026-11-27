<script setup lang="ts">
import ImageUploader from '@/components/common/ImageUploader.vue'
import type { FieldErrors } from '@/utils/siteConfigForm'

/**
 * 站点基本信息 + 品牌素材
 *
 * 只负责渲染与双向绑定，不碰任何业务状态 ——
 * 脏标记、保存、发布都在页面层。
 */

const props = defineProps<{
  /** 站点名称 */
  siteName: string
  /** Slogan */
  slogan: string
  /** SEO 描述 */
  seoDescription: string
  /** 联系邮箱 */
  email: string
  /** Logo 地址（站内相对路径或 http(s) 链接） */
  logoUrl: string
  /** 头像地址 */
  avatarUrl: string
  /** 字段级错误 */
  errors: FieldErrors
}>()

const emit = defineEmits<{
  'update:siteName': [value: string]
  'update:slogan': [value: string]
  'update:seoDescription': [value: string]
  'update:email': [value: string]
  'update:logoUrl': [value: string | null]
  'update:avatarUrl': [value: string | null]
}>()
</script>

<template>
  <div class="site-config-basic">
    <section class="site-config-basic__group">
      <h2 class="site-config-basic__group-title">基本信息</h2>
      <p class="site-config-basic__group-desc">站点名称、Slogan 与 SEO 描述。</p>

      <div class="site-config-basic__fields">
        <el-form-item label="站点名称" :error="props.errors.siteName" required>
          <el-input
            :model-value="props.siteName"
            placeholder="例如 JID's Space"
            maxlength="64"
            show-word-limit
            @update:model-value="(v: string) => emit('update:siteName', v)"
          />
        </el-form-item>

        <el-form-item label="站点 Slogan" :error="props.errors.slogan">
          <el-input
            :model-value="props.slogan"
            placeholder="一句话介绍这个站点"
            maxlength="60"
            show-word-limit
            @update:model-value="(v: string) => emit('update:slogan', v)"
          />
        </el-form-item>

        <el-form-item label="SEO 描述" :error="props.errors.seoDescription">
          <el-input
            :model-value="props.seoDescription"
            type="textarea"
            :rows="3"
            placeholder="用于搜索引擎结果摘要"
            maxlength="160"
            show-word-limit
            @update:model-value="(v: string) => emit('update:seoDescription', v)"
          />
        </el-form-item>

        <el-form-item label="联系邮箱" :error="props.errors.email">
          <el-input
            :model-value="props.email"
            placeholder="you@example.com"
            maxlength="128"
            @update:model-value="(v: string) => emit('update:email', v)"
          />
        </el-form-item>
      </div>
    </section>

    <section class="site-config-basic__group">
      <h2 class="site-config-basic__group-title">品牌素材</h2>
      <p class="site-config-basic__group-desc">站点 Logo 与个人头像。</p>

      <div class="site-config-basic__assets">
        <ImageUploader
          :model-value="props.logoUrl || null"
          label="站点 Logo"
          placeholder="/api/site-assets/logo.png 或 https://…"
          @update:model-value="(v: string | null) => emit('update:logoUrl', v)"
        />
        <ImageUploader
          :model-value="props.avatarUrl || null"
          label="个人头像"
          circle
          placeholder="/api/site-assets/avatar.png 或 https://…"
          @update:model-value="(v: string | null) => emit('update:avatarUrl', v)"
        />
      </div>
    </section>
  </div>
</template>

<style scoped>
.site-config-basic__group {
  padding-bottom: var(--space-6);
  border-bottom: 1px solid var(--color-border-lighter);
}

.site-config-basic__group:last-child {
  padding-bottom: 0;
  border-bottom: none;
}

.site-config-basic__group-title {
  font-size: var(--font-size-h2);
  font-weight: 600;
  line-height: 32px;
}

.site-config-basic__group-desc {
  margin: var(--space-1) 0 var(--space-5);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.site-config-basic__fields {
  max-width: 640px;
}

.site-config-basic__assets {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-6);
}

@media (max-width: 767px) {
  /* 移动端素材区上下排列 */
  .site-config-basic__assets {
    grid-template-columns: 1fr;
    gap: var(--space-5);
  }
}
</style>
