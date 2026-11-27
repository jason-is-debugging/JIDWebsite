<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import PageHeader from '@/components/common/PageHeader.vue'
import StateBlock from '@/components/common/StateBlock.vue'
import SiteConfigBasicFields from '@/components/admin/SiteConfigBasicFields.vue'
import SiteConfigFooterSocial from '@/components/admin/SiteConfigFooterSocial.vue'
import SiteConfigHomeBlocks from '@/components/admin/SiteConfigHomeBlocks.vue'
import SiteConfigAboutEditor from '@/components/admin/SiteConfigAboutEditor.vue'
import { useSiteConfigEditor } from '@/composables/useSiteConfigEditor'
import { useMediaQuery } from '@/composables/useMediaQuery'
import type { SocialLink } from '@/types/siteConfig'

/**
 * 站点配置页
 *
 * 草稿 / 发布双版本：保存只写草稿（前台不变），发布才生效
 * PUT 是整表覆盖语义 —— 提交时必须回传完整对象，未提交的字段会被清空
 *
 * 职责分工：
 *   - 草稿 / 发布流程 → composables/useSiteConfigEditor.ts
 *   - 表单纯逻辑 → utils/siteConfigForm.ts
 *   - 表单分组渲染 → components/admin/SiteConfig*.vue
 *   - 本文件只管页面布局与字段绑定
 */
const editor = useSiteConfigEditor()

const {
  loading,
  loadError,
  notPublished,
  saving,
  publishing,
  resetting,
  saveError,
  form,
  fieldErrors,
} = editor

/** 移动端 —— 关于页编辑器在移动端强制只写 */
const isMobile = useMediaQuery('(max-width: 767px)')

/** 编辑器布局 */
const editorLayout = ref<'write' | 'preview' | 'split'>('split')

/** 页头提示：后端说有未发布修改，或本地有未保存修改 */
const badge = computed(() => editor.badgeText())

onMounted(async () => {
  await editor.loadDraft()
})

/**
 * 字段更新处理器
 *
 * 统一在 script 里写，模板只绑定函数名 ——
 * 模板内联箭头函数里给 ref 对象赋值，
 * Vue 编译器生成的代码会多解一层 .value，类型检查会报错
 */
function updateSiteName(value: string): void {
  form.value.siteName = value
}

function updateSlogan(value: string): void {
  form.value.slogan = value
}

function updateSeoDescription(value: string): void {
  form.value.seoDescription = value
}

function updateEmail(value: string): void {
  form.value.email = value
}

function updateLogoUrl(value: string | null): void {
  form.value.logoUrl = value ?? ''
}

function updateAvatarUrl(value: string | null): void {
  form.value.avatarUrl = value ?? ''
}

function updateFooterCopyright(value: string): void {
  form.value.footerCopyright = value
}

function updateIcpNumber(value: string): void {
  form.value.icpNumber = value
}

function updateSocialLinks(value: SocialLink[]): void {
  form.value.socialLinks = value
}

function updateShowBlog(value: boolean): void {
  form.value.home.showBlog = value
}

function updateBlogCount(value: number): void {
  form.value.home.blogCount = value
}

function updateShowDrive(value: boolean): void {
  form.value.home.showDrive = value
}

function updateDriveCount(value: number): void {
  form.value.home.driveCount = value
}

function updateAboutMd(value: string): void {
  form.value.aboutMd = value
}

function updateEditorLayout(value: 'write' | 'preview' | 'split'): void {
  editorLayout.value = value
}

/** 离开页面时提醒未保存的修改 */
onBeforeRouteLeave(async () => editor.confirmLeave())
</script>

<template>
  <div class="site-config-view">
    <PageHeader
      title="站点配置"
      desc="修改站点门面。保存草稿不影响前台，发布后前台立即生效。"
      :badge="badge"
    >
      <template #actions>
        <el-button
          :loading="resetting"
          :disabled="saving || publishing"
          @click="editor.handleReset"
        >
          放弃草稿
        </el-button>
        <el-button :loading="saving" :disabled="publishing" @click="editor.handleSave">
          保存草稿
        </el-button>
        <el-button type="primary" :loading="publishing" :disabled="saving" @click="editor.handlePublish">
          保存并发布
        </el-button>
      </template>
    </PageHeader>

    <el-alert
      v-if="saveError"
      :title="saveError"
      type="error"
      closable
      show-icon
      class="site-config-view__alert"
      @close="saveError = ''"
    />

    <StateBlock v-if="loading" status="loading" :loading="4" />

    <StateBlock
      v-else-if="loadError"
      status="error"
      :message="loadError"
      @retry="editor.loadDraft"
    />

    <div v-else class="site-config-view__body">
      <!-- 全新部署引导 -->
      <el-alert
        v-if="notPublished"
        title="站点配置尚未发布，先填写并保存第一份配置，然后点「保存并发布」让前台生效。"
        type="info"
        :closable="false"
        show-icon
        class="site-config-view__alert"
      />

      <!-- 分组 1-2：基本信息 + 品牌素材 -->
      <SiteConfigBasicFields
        :site-name="form.siteName"
        :slogan="form.slogan"
        :seo-description="form.seoDescription"
        :email="form.email"
        :logo-url="form.logoUrl"
        :avatar-url="form.avatarUrl"
        :errors="fieldErrors"
        @update:site-name="updateSiteName"
        @update:slogan="updateSlogan"
        @update:seo-description="updateSeoDescription"
        @update:email="updateEmail"
        @update:logo-url="updateLogoUrl"
        @update:avatar-url="updateAvatarUrl"
      />

      <!-- 分组 3：页脚与社交 -->
      <SiteConfigFooterSocial
        :footer-copyright="form.footerCopyright"
        :icp-number="form.icpNumber"
        :social-links="form.socialLinks"
        :errors="fieldErrors"
        @update:footer-copyright="updateFooterCopyright"
        @update:icp-number="updateIcpNumber"
        @update:social-links="updateSocialLinks"
      />

      <!-- 分组 4：首页区块 -->
      <SiteConfigHomeBlocks
        :show-blog="form.home.showBlog"
        :blog-count="form.home.blogCount"
        :show-drive="form.home.showDrive"
        :drive-count="form.home.driveCount"
        @update:show-blog="updateShowBlog"
        @update:blog-count="updateBlogCount"
        @update:show-drive="updateShowDrive"
        @update:drive-count="updateDriveCount"
      />

      <!-- 分组 5：关于页正文 -->
      <SiteConfigAboutEditor
        :model-value="form.aboutMd"
        :layout="editorLayout"
        :mobile="isMobile"
        @update:model-value="updateAboutMd"
        @update:layout="updateEditorLayout"
      />
    </div>
  </div>
</template>

<style scoped>
.site-config-view {
  display: flex;
  flex-direction: column;
  gap: var(--space-5);
}

.site-config-view__alert {
  margin-bottom: 0;
}

.site-config-view__body {
  display: flex;
  flex-direction: column;
  gap: var(--space-6);
}
</style>
