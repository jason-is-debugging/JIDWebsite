<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import PageHeader from '@/components/common/PageHeader.vue'
import StateBlock from '@/components/common/StateBlock.vue'
import ImageUploader from '@/components/common/ImageUploader.vue'
import SocialLinkEditor from '@/components/common/SocialLinkEditor.vue'
import AboutContentField from '@/components/common/AboutContentField.vue'
import {
  getDraftConfig,
  publishConfig,
  resetDraftConfig,
  saveDraftConfig,
} from '@/api/siteConfig'
import { useSiteConfigStore } from '@/stores/siteConfig'
import { ApiCode, ApiError } from '@/types/common'
import { normalizeCode } from '@/utils/error'
import type { DraftSiteConfig, SaveSiteConfigRequest, SocialLink } from '@/types/siteConfig'

/**
 * 站点配置页
 *
 * 草稿 / 发布双版本：保存只写草稿（前台不变），发布才生效
 * PUT 是整表覆盖语义 —— 提交时必须回传完整对象，未提交的字段会被清空
 */

const siteConfigStore = useSiteConfigStore()

/** 加载中 */
const loading = ref(true)
/** 页面级错误 */
const loadError = ref<string | null>(null)
/** 配置尚未发布且无草稿 —— 全新部署的正常状态 */
const notPublished = ref(false)
/** 保存 / 发布 / 重置中的状态 */
const saving = ref(false)
const publishing = ref(false)
const resetting = ref(false)
/** 顶部汇总错误 */
const saveError = ref('')

/** 编辑器布局 */
const editorLayout = ref<'write' | 'preview' | 'split'>('split')

/** 是否有未保存的修改 */
const dirty = ref(false)

/**
 * 表单草稿
 *
 * 用可空字符串而不是 string | null，让 el-input 直接双向绑定；
 * 空字符串在提交时统一转成 null
 */
interface SiteConfigForm {
  site_name: string
  logo_url: string
  avatar_url: string
  slogan: string
  seo_description: string
  footer_copyright: string
  icp_number: string
  about_md: string
  email: string
  social_links: SocialLink[]
  home: {
    show_blog: boolean
    show_drive: boolean
    blog_count: number
    drive_count: number
  }
}

const form = ref<SiteConfigForm>({
  site_name: '',
  logo_url: '',
  avatar_url: '',
  slogan: '',
  seo_description: '',
  footer_copyright: '',
  icp_number: '',
  about_md: '',
  email: '',
  social_links: [],
  home: {
    show_blog: true,
    show_drive: true,
    blog_count: 5,
    drive_count: 5,
  },
})

/** 后端返回的草稿元信息 */
const draftMeta = ref<{ has_unpublished_changes: boolean; version: number }>({
  has_unpublished_changes: false,
  version: 0,
})

onMounted(async () => {
  await loadDraft()
})

async function loadDraft(): Promise<void> {
  loading.value = true
  loadError.value = null
  try {
    const draft: DraftSiteConfig = await getDraftConfig()
    applyDraft(draft)
    notPublished.value = false
  } catch (err) {
    if (err instanceof ApiError) {
      const code = normalizeCode(err.code)
      // 10003 = 配置尚未发布且无草稿，全新部署的正常状态
      if (code === ApiCode.VALIDATION_FAILED) {
        notPublished.value = true
        applyDraft({
          version: 0,
          status: 'draft',
          source: 'published',
          published_at: null,
          updated_at: '',
          has_unpublished_changes: false,
          site_name: '',
          logo_url: null,
          avatar_url: null,
          slogan: null,
          seo_description: null,
          footer_copyright: null,
          icp_number: null,
          about_md: null,
          email: null,
          social_links: [],
          home: { show_blog: true, show_drive: true, blog_count: 5, drive_count: 5 },
        })
      } else {
        loadError.value = err.message || '配置加载失败'
      }
    } else {
      loadError.value = '配置加载失败'
    }
  } finally {
    loading.value = false
  }
}

/** 用草稿数据填充表单 */
function applyDraft(draft: DraftSiteConfig): void {
  form.value.site_name = draft.site_name
  form.value.logo_url = draft.logo_url ?? ''
  form.value.avatar_url = draft.avatar_url ?? ''
  form.value.slogan = draft.slogan ?? ''
  form.value.seo_description = draft.seo_description ?? ''
  form.value.footer_copyright = draft.footer_copyright ?? ''
  form.value.icp_number = draft.icp_number ?? ''
  form.value.about_md = draft.about_md ?? ''
  form.value.email = draft.email ?? ''
  form.value.social_links = draft.social_links.map((link) => ({ ...link }))
  form.value.home = {
    show_blog: draft.home.show_blog,
    show_drive: draft.home.show_drive,
    blog_count: draft.home.blog_count,
    drive_count: draft.home.drive_count,
  }
  draftMeta.value = {
    has_unpublished_changes: draft.has_unpublished_changes,
    version: draft.version,
  }
  dirty.value = false
}

// 表单变化 → 标记为脏
watch(
  form,
  () => {
    dirty.value = true
  },
  { deep: true },
)

/** 页头提示：后端说有未发布修改，或本地有未保存修改 */
const badge = computed(() => {
  if (dirty.value) return '有未保存的修改'
  if (draftMeta.value.has_unpublished_changes) return '有未发布的修改'
  return ''
})

/**
 * 字段级错误
 *
 * 用具名接口而非 Record<string, string> ——
 * 模板里 `fieldErrors.xxx` 才能有精确类型，
 * 且 reactive 对象在模板里的属性访问会被 vue-tsc 误判成 Ref 访问
 */
interface FieldErrors {
  site_name: string
  slogan: string
  seo_description: string
  email: string
  logo_url: string
  avatar_url: string
  icp_number: string
  footer_copyright: string
}

/** 客户端校验 —— 后端还会再校验一遍，这里先给出即时提示 */
const fieldErrors = ref<FieldErrors>({
  site_name: '',
  slogan: '',
  seo_description: '',
  email: '',
  logo_url: '',
  avatar_url: '',
  icp_number: '',
  footer_copyright: '',
})

function validate(): boolean {
  fieldErrors.value.site_name = form.value.site_name.trim() ? '' : '请输入站点名称'
  // 上限与后端校验、契约 §1.9 一致
  fieldErrors.value.slogan = form.value.slogan.length > 60 ? '最多 60 字' : ''
  fieldErrors.value.seo_description = form.value.seo_description.length > 160 ? '最多 160 字' : ''
  fieldErrors.value.footer_copyright = form.value.footer_copyright.length > 200 ? '最多 200 字' : ''
  fieldErrors.value.icp_number = form.value.icp_number.length > 64 ? '最多 64 字' : ''

  const email = form.value.email.trim()
  fieldErrors.value.email = !email ? '' : email.includes('@') ? '' : '邮箱地址格式不正确'

  fieldErrors.value.logo_url = validateAssetUrl(form.value.logo_url)
  fieldErrors.value.avatar_url = validateAssetUrl(form.value.avatar_url)

  return !Object.values(fieldErrors).some(Boolean)
}

/** Logo / 头像地址校验：站内相对路径或 http(s) URL */
function validateAssetUrl(value: string): string {
  if (!value.trim()) return ''
  const trimmed = value.trim()
  const isRelative = trimmed.startsWith('/') && !trimmed.startsWith('//')
  const isHttp = /^https?:\/\//i.test(trimmed)
  if (!isRelative && !isHttp) return '需为以 / 开头的站内路径或 http(s) 链接'
  if (trimmed.length > 512) return '最长 512 个字符'
  return ''
}

/** 空字符串统一转成 null */
function orNull(value: string): string | null {
  const trimmed = value.trim()
  return trimmed ? trimmed : null
}

/** 组装提交体 —— 必须包含全部字段（PUT 整表覆盖语义） */
function buildRequest(): SaveSiteConfigRequest {
  return {
    site_name: form.value.site_name.trim(),
    logo_url: orNull(form.value.logo_url),
    avatar_url: orNull(form.value.avatar_url),
    slogan: orNull(form.value.slogan),
    seo_description: orNull(form.value.seo_description),
    footer_copyright: orNull(form.value.footer_copyright),
    icp_number: orNull(form.value.icp_number),
    about_md: form.value.about_md.trim() ? form.value.about_md : null,
    email: orNull(form.value.email),
    social_links: form.value.social_links.map((link, index) => ({
      name: link.name.trim(),
      kind: link.kind,
      url: link.url.trim(),
      icon: link.icon,
      enabled: link.enabled,
      // 提交前把 sort_order 归一化为 1..n 连续值
      sort_order: index + 1,
    })),
    home: {
      show_blog: form.value.home.show_blog,
      show_drive: form.value.home.show_drive,
      blog_count: form.value.home.blog_count,
      drive_count: form.value.home.drive_count,
    },
  }
}

/** 保存草稿 —— 不影响前台 */
async function handleSave(): Promise<void> {
  if (saving.value) return
  saveError.value = ''
  if (!validate()) {
    saveError.value = '请先修正表单中的问题'
    return
  }

  saving.value = true
  try {
    const result = await saveDraftConfig(buildRequest())
    draftMeta.value = {
      has_unpublished_changes: result.has_unpublished_changes,
      version: result.version,
    }
    dirty.value = false
    ElMessage.success('草稿已保存，发布后前台才会生效')
  } catch (err) {
    saveError.value = err instanceof ApiError ? err.message : '保存失败，请稍后再试'
  } finally {
    saving.value = false
  }
}

/** 发布 —— 前台立即生效 */
async function handlePublish(): Promise<void> {
  if (publishing.value) return
  saveError.value = ''
  if (!validate()) {
    saveError.value = '请先修正表单中的问题'
    return
  }

  publishing.value = true
  try {
    // 先保存草稿再发布，保证发布的是当前表单内容
    await saveDraftConfig(buildRequest())
    await publishConfig()
    // 发布成功后刷新前台配置
    await siteConfigStore.refresh()
    dirty.value = false
    ElMessage.success('已发布，前台立即生效')
    await loadDraft()
  } catch (err) {
    saveError.value = err instanceof ApiError ? err.message : '发布失败，请稍后再试'
  } finally {
    publishing.value = false
  }
}

/** 放弃草稿 —— 危险操作，二次确认 */
async function handleReset(): Promise<void> {
  if (resetting.value) return
  try {
    await ElMessageBox.confirm(
      '确定要放弃当前草稿吗？草稿中的所有修改都会丢失，恢复为已发布版本的内容。此操作不可撤销。',
      '放弃草稿',
      { type: 'warning', confirmButtonText: '放弃草稿', cancelButtonText: '取消' },
    )
  } catch {
    return
  }

  resetting.value = true
  try {
    await resetDraftConfig()
    await loadDraft()
    ElMessage.success('已放弃草稿，恢复为已发布版本')
  } catch (err) {
    saveError.value = err instanceof ApiError ? err.message : '放弃草稿失败'
  } finally {
    resetting.value = false
  }
}

/** 离开页面时提醒未保存的修改 */
onBeforeRouteLeave(async () => {
  if (!dirty.value) return true
  try {
    await ElMessageBox.confirm('有未保存的修改，确定要离开吗？', '未保存的修改', {
      type: 'warning',
      confirmButtonText: '离开',
      cancelButtonText: '继续编辑',
    })
    return true
  } catch {
    return false
  }
})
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
          @click="handleReset"
        >
          放弃草稿
        </el-button>
        <el-button :loading="saving" :disabled="publishing" @click="handleSave">
          保存草稿
        </el-button>
        <el-button type="primary" :loading="publishing" :disabled="saving" @click="handlePublish">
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
      @retry="loadDraft"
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

      <!-- 分组 1：基本信息 -->
      <section class="site-config-view__group">
        <h2 class="site-config-view__group-title">基本信息</h2>
        <p class="site-config-view__group-desc">站点名称、Slogan 与 SEO 描述。</p>

        <div class="site-config-view__fields">
          <el-form-item label="站点名称" :error="fieldErrors.site_name" required>
            <el-input
              v-model="form.site_name"
              placeholder="例如 JID's Space"
              maxlength="64"
              show-word-limit
            />
          </el-form-item>

          <el-form-item label="站点 Slogan" :error="fieldErrors.slogan">
            <el-input
              v-model="form.slogan"
              placeholder="一句话介绍这个站点"
              maxlength="60"
              show-word-limit
            />
          </el-form-item>

          <el-form-item label="SEO 描述" :error="fieldErrors.seo_description">
            <el-input
              v-model="form.seo_description"
              type="textarea"
              :rows="3"
              placeholder="用于搜索引擎结果摘要"
              maxlength="160"
              show-word-limit
            />
          </el-form-item>

          <el-form-item label="联系邮箱" :error="fieldErrors.email">
            <el-input v-model="form.email" placeholder="you@example.com" maxlength="128" />
          </el-form-item>
        </div>
      </section>

      <!-- 分组 2：品牌素材 -->
      <section class="site-config-view__group">
        <h2 class="site-config-view__group-title">品牌素材</h2>
        <p class="site-config-view__group-desc">站点 Logo 与个人头像。</p>

        <div class="site-config-view__assets">
          <ImageUploader
            :model-value="form.logo_url || null"
            label="站点 Logo"
            placeholder="/api/site-assets/logo.png 或 https://…"
            @update:model-value="(v: string | null) => (form.logo_url = v ?? '')"
          />
          <ImageUploader
            :model-value="form.avatar_url || null"
            label="个人头像"
            circle
            placeholder="/api/site-assets/avatar.png 或 https://…"
            @update:model-value="(v: string | null) => (form.avatar_url = v ?? '')"
          />
        </div>
      </section>

      <!-- 分组 3：页脚与社交 -->
      <section class="site-config-view__group">
        <h2 class="site-config-view__group-title">页脚与社交</h2>
        <p class="site-config-view__group-desc">留空的项在前台不显示。</p>

        <div class="site-config-view__fields">
          <el-form-item label="页脚版权" :error="fieldErrors.footer_copyright">
            <el-input
              v-model="form.footer_copyright"
              placeholder="留空则自动显示 © 年份 站点名"
              maxlength="200"
            />
          </el-form-item>

          <el-form-item label="备案号" :error="fieldErrors.icp_number">
            <el-input v-model="form.icp_number" placeholder="留空则不显示" maxlength="64" />
          </el-form-item>

          <el-form-item label="社交链接">
            <SocialLinkEditor
              :model-value="form.social_links"
              @update:model-value="(v: SocialLink[]) => (form.social_links = v)"
            />
          </el-form-item>
        </div>
      </section>

      <!-- 分组 4：首页区块 -->
      <section class="site-config-view__group">
        <h2 class="site-config-view__group-title">首页区块</h2>
        <p class="site-config-view__group-desc">控制首页展示哪些聚合区块，展示多少条。</p>

        <div class="site-config-view__fields">
          <el-form-item label="显示最新文章区块">
            <el-switch v-model="form.home.show_blog" />
          </el-form-item>

          <el-form-item label="文章展示条数">
            <el-input-number v-model="form.home.blog_count" :min="1" :max="20" />
          </el-form-item>

          <el-form-item label="显示最新文件区块">
            <el-switch v-model="form.home.show_drive" />
          </el-form-item>

          <el-form-item label="文件展示条数">
            <el-input-number v-model="form.home.drive_count" :min="1" :max="20" />
          </el-form-item>
        </div>
      </section>

      <!-- 分组 5：关于页正文 -->
      <section class="site-config-view__group">
        <h2 class="site-config-view__group-title">关于页正文</h2>
        <p class="site-config-view__group-desc">
          用 Markdown 编写，右侧预览与前台渲染效果完全一致。
        </p>

        <AboutContentField
          :model-value="form.about_md"
          :layout="editorLayout"
          @update:model-value="(v: string | null) => (form.about_md = v ?? '')"
          @update:layout="(v) => (editorLayout = v)"
        />
      </section>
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

.site-config-view__group {
  padding-bottom: var(--space-6);
  border-bottom: 1px solid var(--color-border-lighter);
}

.site-config-view__group:last-child {
  padding-bottom: 0;
  border-bottom: none;
}

.site-config-view__group-title {
  font-size: var(--font-size-h2);
  font-weight: 600;
  line-height: 32px;
}

.site-config-view__group-desc {
  margin: var(--space-1) 0 var(--space-5);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.site-config-view__fields {
  max-width: 640px;
}

.site-config-view__assets {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: var(--space-6);
}

@media (max-width: 767px) {
  /* 移动端素材区上下排列 */
  .site-config-view__assets {
    grid-template-columns: 1fr;
    gap: var(--space-5);
  }
}
</style>
