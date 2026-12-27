import { http } from '@/api/client'
import { resolveApiPath } from '@/api/drive'
import type { Article } from '@/types/blog'
import type { HomeAggregateResponse } from '@/types/home'
import type { PublicDriveNode, PublicDriveNodeDetail, DriveNodeDetail } from '@/types/drive'
import type { PreviewKind } from '@/types/phaseFour'
import type {
  AdminDriveSearchHit,
  ArticleUploadConflict,
  ArticleUploadParsePayload,
  CommitUploadArticleRequest,
  CommitUploadArticleResponse,
  DriveSearchResponse,
  MediaReference,
  PublicDriveSearchHit,
} from '@/types/phaseFour'

/** 预览弹窗统一详情接口类型 */
export type PreviewDetail = PublicDriveNodeDetail | DriveNodeDetail
export type { PreviewKind }

/**
 * 阶段四新增接口 —— 首页聚合 / 网盘检索 / 引用统计 / 本地 Markdown 推送
 *
 * ⚠️ 首页两个区块各走独立接口（H-03），任一失败不影响另一块。
 * ⚠️ 所有过滤 / 剪枝在服务端完成，前端不做内存二次过滤。
 * ⚠️ 首页最新文章条目后端返回 `ArticleBrief`（平铺 category_id / category_name），
 *    这里统一补齐前端 `Article` 的 `category` 对象形状。
 */

/** GET /api/home/articles —— 置顶优先、发布时间倒序的公开文章 */
export async function getHomeLatestArticles(): Promise<HomeAggregateResponse<Article>> {
  const res = await http.get<
    never,
    { items: Array<Partial<Article> & { categoryId?: number | null; categoryName?: string | null; categorySlug?: string | null }> }
  >('/home/articles')
  return {
    items: res.items.map((item) => ({
      id: item.id ?? 0,
      title: item.title ?? '',
      slug: item.slug ?? '',
      summary: item.summary ?? '',
      coverUrl: item.coverUrl ? resolveApiPath(item.coverUrl) : null,
      coverNodeId: item.coverNodeId ?? null,
      category:
        item.category ??
        (item.categoryId != null && item.categoryName != null
          ? { id: item.categoryId, name: item.categoryName, slug: item.categorySlug ?? '' }
          : null),
      tags: item.tags ?? [],
      visibility: item.visibility ?? 'public',
      isTop: item.isTop ?? false,
      viewCount: item.viewCount ?? 0,
      publishedAt: item.publishedAt ?? null,
      createdAt: item.createdAt ?? '',
      updatedAt: item.updatedAt ?? '',
    })),
  }
}

/** GET /api/home/files —— 上传时间倒序、实际公开的文件 */
export async function getHomeLatestFiles(): Promise<HomeAggregateResponse<PublicDriveNode>> {
  return http.get<never, HomeAggregateResponse<PublicDriveNode>>('/home/files')
}

/** GET /api/drive/search —— 访客文件名模糊搜索，结果带完整路径 */
export async function searchPublicDrive(q: string): Promise<DriveSearchResponse<PublicDriveSearchHit>> {
  return http.get<never, DriveSearchResponse<PublicDriveSearchHit>>('/drive/search', {
    params: { keyword: q },
  })
}

/** GET /api/admin/drive/search —— 后台文件名模糊搜索 */
export async function searchAdminDrive(q: string): Promise<DriveSearchResponse<AdminDriveSearchHit>> {
  return http.get<never, DriveSearchResponse<AdminDriveSearchHit>>('/admin/drive/search', {
    params: { keyword: q },
  })
}

/** GET /api/admin/media/nodes/{id}/refs —— 文件被哪些文章 / 配置项引用 */
export async function getDriveReferences(id: number): Promise<{
  count: number
  references: MediaReference[]
}> {
  return http.get<never, { count: number; references: MediaReference[] }>(
    `/admin/media/nodes/${id}/refs`,
  )
}

/** GET /api/admin/drive/nodes/{id}/markdown —— 读取 Markdown 源码 */
export async function readDriveFileContent(id: number): Promise<{ content: string }> {
  return http.get<never, { content: string }>(`/admin/drive/nodes/${id}/markdown`)
}

/** PUT /api/admin/drive/nodes/{id}/markdown —— 在线编辑 .md 内容 */
export async function updateDriveFileContent(
  id: number,
  content: string,
): Promise<{ node: DriveNodeDetail }> {
  return http.put<never, { node: DriveNodeDetail }>(`/admin/drive/nodes/${id}/markdown`, { content })
}

/** POST /api/admin/drive/media-dirs —— 一键创建 media/images|videos|attachments */
export async function ensureMediaDirs(): Promise<{ created: number[]; existing: string[] }> {
  return http.post<never, { created: number[]; existing: string[] }>('/admin/drive/media-dirs')
}

/** POST /api/admin/blog/articles/parse-markdown —— 上传并解析 .md，只解析不入库 */
export async function parseUploadedMarkdown(file: File): Promise<ArticleUploadParsePayload> {
  const form = new FormData()
  form.append('file', file)
  return http.post<never, ArticleUploadParsePayload>('/admin/blog/articles/parse-markdown', form)
}

/** POST /api/admin/blog/articles/import-markdown —— 按确认页参数入库 */
export async function commitUploadedArticle(
  req: CommitUploadArticleRequest,
): Promise<CommitUploadArticleResponse> {
  return http.post<never, CommitUploadArticleResponse>('/admin/blog/articles/import-markdown', req)
}

export type { ArticleUploadConflict }
