import { http } from '@/api/client'
import { USE_MOCK } from '@/mocks'
import {
  mockDelay,
  mockGetDraftConfig,
  mockGetPublishedConfig,
  mockPublishConfig,
  mockResetDraftConfig,
  mockSaveDraftConfig,
} from '@/mocks/siteConfigApi'
import type {
  DraftSiteConfig,
  PublishSiteConfigResponse,
  PublicSiteConfig,
  ResetSiteConfigResponse,
  SaveSiteConfigRequest,
  SaveSiteConfigResponse,
} from '@/types/siteConfig'

/**
 * GET /api/site-config —— 读取已发布配置（前台用）
 * 从未发布过时后端返回 404 + code 10003，这是正常状态，由调用方区分
 */
export async function getPublishedConfig(): Promise<PublicSiteConfig> {
  if (USE_MOCK) return mockDelay(mockGetPublishedConfig())
  return http.get<never, PublicSiteConfig>('/site-config')
}

/** GET /api/admin/site-config —— 读取草稿配置（后台编辑页初始值） */
export async function getDraftConfig(): Promise<DraftSiteConfig> {
  if (USE_MOCK) return mockDelay(mockGetDraftConfig())
  return http.get<never, DraftSiteConfig>('/admin/site-config')
}

/**
 * PUT /api/admin/site-config —— 保存草稿配置
 * 整表覆盖语义：必须提交完整对象，未提交的字段会被清空
 */
export async function saveDraftConfig(req: SaveSiteConfigRequest): Promise<SaveSiteConfigResponse> {
  if (USE_MOCK) {
    void req
    return mockDelay(mockSaveDraftConfig())
  }
  return http.put<never, SaveSiteConfigResponse>('/admin/site-config', req)
}

/** POST /api/admin/site-config/publish —— 发布草稿，前台立即生效 */
export async function publishConfig(): Promise<PublishSiteConfigResponse> {
  if (USE_MOCK) return mockDelay(mockPublishConfig())
  return http.post<never, PublishSiteConfigResponse>('/admin/site-config/publish')
}

/** POST /api/admin/site-config/reset —— 放弃草稿，回到已发布版本内容 */
export async function resetDraftConfig(): Promise<ResetSiteConfigResponse> {
  if (USE_MOCK) return mockDelay(mockResetDraftConfig())
  return http.post<never, ResetSiteConfigResponse>('/admin/site-config/reset')
}
