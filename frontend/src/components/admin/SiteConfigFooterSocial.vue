<script setup lang="ts">
import SocialLinkEditor from '@/components/common/SocialLinkEditor.vue'
import type { SocialLink } from '@/types/siteConfig'
import type { FieldErrors } from '@/utils/siteConfigForm'

/**
 * 页脚版权 + 备案号 + 社交链接
 *
 * 社交链接的增删改与排序都由 SocialLinkEditor 自己负责，
 * 这里只做转发。
 */

const props = defineProps<{
  /** 页脚版权文案 */
  footerCopyright: string
  /** 备案号 */
  icpNumber: string
  /** 社交链接列表 */
  socialLinks: SocialLink[]
  /** 字段级错误 */
  errors: FieldErrors
}>()

const emit = defineEmits<{
  'update:footerCopyright': [value: string]
  'update:icpNumber': [value: string]
  'update:socialLinks': [value: SocialLink[]]
}>()
</script>

<template>
  <section class="site-config-footer-social">
    <h2 class="site-config-footer-social__group-title">页脚与社交</h2>
    <p class="site-config-footer-social__group-desc">留空的项在前台不显示。</p>

    <div class="site-config-footer-social__fields">
      <el-form-item label="页脚版权" :error="props.errors.footerCopyright">
        <el-input
          :model-value="props.footerCopyright"
          placeholder="留空则自动显示 © 年份 站点名"
          maxlength="200"
          @update:model-value="(v: string) => emit('update:footerCopyright', v)"
        />
      </el-form-item>

      <el-form-item label="备案号" :error="props.errors.icpNumber">
        <el-input
          :model-value="props.icpNumber"
          placeholder="留空则不显示"
          maxlength="64"
          @update:model-value="(v: string) => emit('update:icpNumber', v)"
        />
      </el-form-item>

      <el-form-item label="社交链接">
        <SocialLinkEditor
          :model-value="props.socialLinks"
          @update:model-value="(v: SocialLink[]) => emit('update:socialLinks', v)"
        />
      </el-form-item>
    </div>
  </section>
</template>

<style scoped>
.site-config-footer-social {
  padding-bottom: var(--space-6);
  border-bottom: 1px solid var(--color-border-lighter);
}

.site-config-footer-social__group-title {
  font-size: var(--font-size-h2);
  font-weight: 600;
  line-height: 32px;
}

.site-config-footer-social__group-desc {
  margin: var(--space-1) 0 var(--space-5);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.site-config-footer-social__fields {
  max-width: 640px;
}
</style>
