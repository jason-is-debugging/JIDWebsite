import { USE_MOCK } from '@/mocks'
import { mockPublicConfig, mockDraftConfig } from '@/mocks/siteConfig'
import type {
  DraftSiteConfig,
  PublicSiteConfig,
  SiteAssetUploadResponse,
} from '@/types/siteConfig'

/**
 * 站点配置的 mock 数据源
 *
 * ⚠️ 仅在 VITE_USE_MOCK=true 时生效。
 * 后端就绪后删掉 .env.local 里的这行即可，前端代码不用改。
 *
 * mock 数据放在 api 层而不是组件层，理由：
 * 组件只认 api 的返回类型，mock 与真实接口的形状必须完全一致，
 * 否则切换 mock / 真实后组件要跟着改
 */

/** 已发布配置 */
export function mockGetPublishedConfig(): PublicSiteConfig {
  return structuredClone(mockPublicConfig)
}

/** 草稿配置 */
export function mockGetDraftConfig(): DraftSiteConfig {
  return structuredClone(mockDraftConfig)
}

/** 保存草稿 —— mock 下只更新内存里的版本号 */
export function mockSaveDraftConfig(): {
  version: number
  status: 'draft'
  savedAt: string
  hasUnpublishedChanges: boolean
} {
  return {
    version: mockDraftConfig.version + 1,
    status: 'draft',
    savedAt: new Date().toISOString(),
    hasUnpublishedChanges: true,
  }
}

/** 发布 —— mock 下把草稿内容同步到已发布配置 */
export function mockPublishConfig(): {
  version: number
  status: 'published'
  publishedAt: string
  updatedAt: string
} {
  const now = new Date().toISOString()
  mockPublicConfig.version += 1
  mockPublicConfig.status = 'published'
  mockPublicConfig.publishedAt = now
  mockPublicConfig.updatedAt = now
  mockPublicConfig.aboutMd = mockDraftConfig.aboutMd
  mockPublicConfig.siteName = mockDraftConfig.siteName
  mockPublicConfig.slogan = mockDraftConfig.slogan
  mockPublicConfig.email = mockDraftConfig.email
  mockPublicConfig.socialLinks = mockDraftConfig.socialLinks.map((link) => ({ ...link }))

  return {
    version: mockPublicConfig.version,
    status: 'published',
    publishedAt: now,
    updatedAt: now,
  }
}

/** 放弃草稿 */
export function mockResetDraftConfig(): {
  version: number
  status: 'draft'
  source: 'published'
  resetAt: string
} {
  mockDraftConfig.version = mockPublicConfig.version
  mockDraftConfig.status = 'draft'
  mockDraftConfig.source = 'published'
  mockDraftConfig.hasUnpublishedChanges = false
  mockDraftConfig.siteName = mockPublicConfig.siteName
  mockDraftConfig.aboutMd = mockPublicConfig.aboutMd

  return {
    version: mockDraftConfig.version,
    status: 'draft',
    source: 'published',
    resetAt: new Date().toISOString(),
  }
}

/**
 * 上传站点素材 —— mock 下生成一个假路径
 *
 * url 已以 /api/ 开头，与真实接口一致（契约 §3.6.1）
 */
export function mockUploadSiteAsset(file: File): SiteAssetUploadResponse {
  const now = new Date()
  const yyyy = String(now.getFullYear())
  const mm = String(now.getMonth() + 1).padStart(2, '0')
  const dd = String(now.getDate()).padStart(2, '0')
  const ext = file.name.split('.').pop()?.toLowerCase() ?? 'png'
  const filename = `sa_${Math.random().toString(16).slice(2, 18)}.${ext}`
  const path = `${yyyy}/${mm}/${dd}/${filename}`

  return {
    url: `/api/site-assets/${path}`,
    path,
    filename,
    mime: file.type || 'image/png',
    size: file.size,
    // 契约明确 width / height 探测失败时为 null，前端不得依赖它们做逻辑判断
    width: null,
    height: null,
  }
}

/** mock 模式下模拟网络延迟，让加载态在开发时能被看到 */
export function mockDelay<T>(value: T, ms = 260): Promise<T> {
  return new Promise((resolve) => {
    window.setTimeout(() => resolve(value), ms)
  })
}

/** 是否启用 mock */
export { USE_MOCK }
