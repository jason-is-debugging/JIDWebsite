import { USE_MOCK } from '@/mocks'
import { mockPublicConfig, mockDraftConfig } from '@/mocks/siteConfig'
import type { DraftSiteConfig, PublicSiteConfig } from '@/types/siteConfig'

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
  saved_at: string
  has_unpublished_changes: boolean
} {
  return {
    version: mockDraftConfig.version + 1,
    status: 'draft',
    saved_at: new Date().toISOString(),
    has_unpublished_changes: true,
  }
}

/** 发布 —— mock 下把草稿内容同步到已发布配置 */
export function mockPublishConfig(): {
  version: number
  status: 'published'
  published_at: string
  updated_at: string
} {
  const now = new Date().toISOString()
  mockPublicConfig.version += 1
  mockPublicConfig.status = 'published'
  mockPublicConfig.published_at = now
  mockPublicConfig.updated_at = now
  mockPublicConfig.about_md = mockDraftConfig.about_md
  mockPublicConfig.site_name = mockDraftConfig.site_name
  mockPublicConfig.slogan = mockDraftConfig.slogan
  mockPublicConfig.email = mockDraftConfig.email
  mockPublicConfig.social_links = mockDraftConfig.social_links.map((link) => ({ ...link }))

  return {
    version: mockPublicConfig.version,
    status: 'published',
    published_at: now,
    updated_at: now,
  }
}

/** 放弃草稿 */
export function mockResetDraftConfig(): {
  version: number
  status: 'draft'
  source: 'published'
  reset_at: string
} {
  mockDraftConfig.version = mockPublicConfig.version
  mockDraftConfig.status = 'draft'
  mockDraftConfig.source = 'published'
  mockDraftConfig.has_unpublished_changes = false
  mockDraftConfig.site_name = mockPublicConfig.site_name
  mockDraftConfig.about_md = mockPublicConfig.about_md

  return {
    version: mockDraftConfig.version,
    status: 'draft',
    source: 'published',
    reset_at: new Date().toISOString(),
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
