<script setup lang="ts">
import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { onBeforeRouteLeave } from 'vue-router'
import { ElMessage, ElMessageBox } from 'element-plus'
import PageHeader from '@/components/common/PageHeader.vue'
import StateBlock from '@/components/common/StateBlock.vue'
import ImageUploader from '@/components/common/ImageUploader.vue'
import SocialLinkEditor from '@/components/common/SocialLinkEditor.vue'
import MarkdownEditor from '@/components/markdown/MarkdownEditor.vue'
import {
  getDraftConfig,
  publishConfig,
  resetDraftConfig,
  saveDraftConfig,
} from '@/api/siteConfig'
import { useSiteConfigStore } from '@/stores/siteConfig'
import { useMediaQuery } from '@/composables/useMediaQuery'
import { ApiCode, ApiError } from '@/types/common'
import { normalizeCode } from '@/utils/error'
import {
  applyDraftToForm,
  buildSaveRequest,
  createEmptyFieldErrors,
  createEmptyForm,
  validateForm,
  type FieldErrors,
  type SiteConfigForm,
} from '@/utils/siteConfigForm'
import type { DraftSiteConfig, SocialLink } from '@/types/siteConfig'

/**
 * 站点配置页
 *
 * 草稿 / 发布双版本：保存只写草稿（前台不变），发布才生效
 * PUT 是整表覆盖语义 —— 提交时必须回传完整对象，未提交的字段会被清空
 *
 * 表单相关的纯逻辑在 utils/siteConfigForm.ts，这里只管交互
 */

const siteConfigStore = useSiteConfigStore()

/** 移动端 —— 关于页编辑器在移动端强制只写 */
const isMobile = useMediaQuery('(max-width: 767px)')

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
 * 正在应用草稿
 *
 * watch 的回调默认异步（flush: 'pre'），applyDraft 的赋值会触发下一轮 watch。
 * 不加这个标志位的话，初始加载完 dirty 就是 true，
 * 管理员什么都没改直接点别的菜单也会被拦下来问"有未保存的修改"
 */
const applying = ref(false)

const form = ref<SiteConfigForm>(createEmptyForm())
const fieldErrors = ref<FieldErrors>(createEmptyFieldErrors())

/** 后端返回的草稿元信息 */
const draftMeta = ref<{ hasUnpublishedChanges: boolean; version: number }>({
  hasUnpublishedChanges: false,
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
          publishedAt: null,
          updatedAt: '',
          hasUnpublishedChanges: false,
          siteName: '',
          logoUrl: null,
          avatarUrl: null,
          slogan: null,
          seoDescription: null,
          footerCopyright: null,
          icpNumber: null,
          aboutMd: null,
          email: null,
          socialLinks: [],
          home: { showBlog: true, showDrive: true, blogCount: 5, driveCount: 5 },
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
  applying.value = true
  form.value = applyDraftToForm(draft)
  draftMeta.value = {
    hasUnpublishedChanges: draft.hasUnpublishedChanges,
    version: draft.version,
  }
  dirty.value = false
  // 等 watch 的这一轮回调跑完再解除抑制，否则 dirty 又会被置回 true
  nextTick(() => {
    applying.value = false
  })
}

// 表单变化 → 标记为脏（应用草稿过程中不标记）
watch(
  form,
  () => {
    if (applying.value) return
    dirty.value = true
  },
  { deep: true },
)

/** 页头提示：后端说有未发布修改，或本地有未保存修改 */
const badge = computed(() => {
  if (dirty.value) return '有未保存的修改'
  if (draftMeta.value.hasUnpublishedChanges) return '有未发布的修改'
  return ''
})

/**
 * 字段更新处理器
 *
 * 统一在 script 里写，模板只绑定函数名 ——
 * 模板内联箭头函数里给 ref 对象赋值，
 * Vue 编译器生成的代码会多解一层 .value，类型检查会报错
 */
function updateLogoUrl(value: string | null): void {
  form.value.logoUrl = value ?? ''
}

function updateAvatarUrl(value: string | null): void {
  form.value.avatarUrl = value ?? ''
}

function updateSocialLinks(value: SocialLink[]): void {
  form.value.socialLinks = value
}

function updateAboutMd(value: string): void {
  form.value.aboutMd = value
}

function updateEditorLayout(value: 'write' | 'preview' | 'split'): void {
  editorLayout.value = value
}

/**
 * 把后端返回的字段级错误映射到对应输入框
 *
 * `field` 是后端原始点号路径（契约 §1.2.1），**不转 camelCase**，
 * 所以这里必须用后端路径名来匹配，不能用前端的 camelCase 字段名
 */
function applyServerFieldErrors(err: ApiError): void {
  if (!err.fieldErrors?.length) return
  const errors = fieldErrors.value
  for (const item of err.fieldErrors) {
    switch (item.field) {
      case 'site_name':
        errors.siteName = item.message
        break
      case 'slogan':
        errors.slogan = item.message
        break
      case 'seo_description':
        errors.seoDescription = item.message
        break
      case 'email':
        errors.email = item.message
        break
      case 'logo_url':
        errors.logoUrl = item.message
        break
      case 'avatar_url':
        errors.avatarUrl = item.message
        break
      case 'icp_number':
        errors.icpNumber = item.message
        break
      case 'footer_copyright':
        errors.footerCopyright = item.message
        break
      default:
        // 未识别的字段不硬塞进某个输入框 —— 顶部汇总已经带上了
        break
    }
  }
}

/** 保存草稿 —— 不影响前台 */
async function handleSave(): Promise<void> {
  if (saving.value) return
  saveError.value = ''
  if (!validateForm(form.value, fieldErrors.value)) {
    saveError.value = '请先修正表单中的问题'
    return
  }

  saving.value = true
  try {
    const result = await saveDraftConfig(buildSaveRequest(form.value))
    draftMeta.value = {
      hasUnpublishedChanges: result.hasUnpublishedChanges,
      version: result.version,
    }
    dirty.value = false
    ElMessage.success('草稿已保存，发布后前台才会生效')
  } catch (err) {
    if (err instanceof ApiError) {
      saveError.value = err.message
      applyServerFieldErrors(err)
    } else {
      saveError.value = '保存失败，请稍后再试'
    }
  } finally {
    saving.value = false
  }
}

/** 发布 —— 前台立即生效 */
async function handlePublish(): Promise<void> {
  if (publishing.value) return
  saveError.value = ''
  if (!validateForm(form.value, fieldErrors.value)) {
    saveError.value = '请先修正表单中的问题'
    return
  }

  publishing.value = true
  /** 草稿是否已保存成功 —— 决定失败提示怎么说 */
  let draftSaved = false
  try {
    // 先保存草稿再发布，保证发布的是当前表单内容
    const saved = await saveDraftConfig(buildSaveRequest(form.value))
    draftSaved = true
    draftMeta.value = {
      hasUnpublishedChanges: saved.hasUnpublishedChanges,
      version: saved.version,
    }
    await publishConfig()
    // 发布成功后刷新前台配置
    await siteConfigStore.refresh()
    dirty.value = false
    ElMessage.success('已发布，前台立即生效')
    await loadDraft()
  } catch (err) {
    const message = err instanceof ApiError ? err.message : '发布失败，请稍后再试'
    // 草稿已写入但发布失败 —— 必须说清楚，否则管理员以为没保存
    saveError.value = draftSaved ? `草稿已保存，但发布失败：${message}` : message
    if (err instanceof ApiError) applyServerFieldErrors(err)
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
          <el-form-item label="站点名称" :error="fieldErrors.siteName" required>
            <el-input
              v-model="form.siteName"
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

          <el-form-item label="SEO 描述" :error="fieldErrors.seoDescription">
            <el-input
              v-model="form.seoDescription"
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
            :model-value="form.logoUrl || null"
            label="站点 Logo"
            placeholder="/api/site-assets/logo.png 或 https://…"
            @update:model-value="updateLogoUrl"
          />
          <ImageUploader
            :model-value="form.avatarUrl || null"
            label="个人头像"
            circle
            placeholder="/api/site-assets/avatar.png 或 https://…"
            @update:model-value="updateAvatarUrl"
          />
        </div>
      </section>

      <!-- 分组 3：页脚与社交 -->
      <section class="site-config-view__group">
        <h2 class="site-config-view__group-title">页脚与社交</h2>
        <p class="site-config-view__group-desc">留空的项在前台不显示。</p>

        <div class="site-config-view__fields">
          <el-form-item label="页脚版权" :error="fieldErrors.footerCopyright">
            <el-input
              v-model="form.footerCopyright"
              placeholder="留空则自动显示 © 年份 站点名"
              maxlength="200"
            />
          </el-form-item>

          <el-form-item label="备案号" :error="fieldErrors.icpNumber">
            <el-input v-model="form.icpNumber" placeholder="留空则不显示" maxlength="64" />
          </el-form-item>

          <el-form-item label="社交链接">
            <SocialLinkEditor
              :model-value="form.socialLinks"
              @update:model-value="updateSocialLinks"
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
            <el-switch v-model="form.home.showBlog" />
          </el-form-item>

          <el-form-item label="文章展示条数">
            <el-input-number v-model="form.home.blogCount" :min="1" :max="20" />
          </el-form-item>

          <el-form-item label="显示最新文件区块">
            <el-switch v-model="form.home.showDrive" />
          </el-form-item>

          <el-form-item label="文件展示条数">
            <el-input-number v-model="form.home.driveCount" :min="1" :max="20" />
          </el-form-item>
        </div>
      </section>

      <!-- 分组 5：关于页正文 -->
      <section id="about" class="site-config-view__group">
        <h2 class="site-config-view__group-title">关于页正文</h2>
        <p class="site-config-view__group-desc">
          用 Markdown 编写，右侧预览与前台渲染效果完全一致。
        </p>

        <MarkdownEditor
          :model-value="form.aboutMd"
          :layout="editorLayout"
          :mobile="isMobile"
          @update:model-value="updateAboutMd"
          @update:layout="updateEditorLayout"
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
