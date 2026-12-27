/**
 * 阶段四新增类型 —— 网盘检索、预览、媒体引用、本地 Markdown 推送
 *
 * 字段与后端 `backend/src/handlers/` 的阶段四接口对齐。
 */

import type { DriveNodeAdmin, PublicDriveNode } from './drive'
import type { Visibility } from './enums'

/** 统一预览弹窗支持的资源类型 */
export type PreviewKind = 'image' | 'markdown' | 'video' | 'audio' | 'unsupported'

/** 搜索结果条目 —— 服务端按角色剪枝后返回，带完整路径 */
export interface DriveSearchHit {
  id: number
  parentId: number | null
  name: string
  /** 完整相对路径（不含前导斜杠），对应后端 `full_path` */
  path: string
  size: number
  mime: string | null
  downloadCount: number
  updatedAt: string
}

/** 搜索响应 —— 与现有平铺分页结构一致 */
export interface DriveSearchResponse<TItem extends DriveSearchHit = DriveSearchHit> {
  items: TItem[]
  total: number
  keyword: string
}

/** 访客搜索结果：无权限字段 */
export type PublicDriveSearchHit = PublicDriveNode & DriveSearchHit
/** 后台搜索结果：带权限字段 */
export type AdminDriveSearchHit = DriveNodeAdmin & DriveSearchHit

/** 媒体引用统计 —— 删除保护与文件详情引用数 */
export interface MediaReference {
  nodeId: number
  refType: string
  refId: number
  title: string
}

/* ---------------- 本地 Markdown 推送 ---------------- */

/** 同 slug 冲突策略 —— 必须管理员显式选择，不默认覆盖 */
export type SlugConflictStrategy = 'overwrite' | 'create_new' | 'error'

/** 分类 / 标签匹配不到时的处理策略 */
export type TaxonomyMissingStrategy = 'create' | 'skip'

/** 解析结果里的 slug 冲突信息 */
export interface ArticleUploadConflict {
  articleId: number
  title: string
  slug: string
}

/** POST /api/admin/blog/articles/parse-markdown 的响应 */
export interface ArticleUploadParsePayload {
  filename: string
  title: string
  slug: string | null
  publishedAt: string | null
  category: string | null
  categoryId: number | null
  categoryName: string | null
  tags: string[]
  tagIds: number[]
  tagNames: string[]
  visibility: Visibility
  summary: string
  cover: string | null
  coverNodeId: number | null
  contentMd: string
  /** 原始文件文本（含 BOM/CRLF 原貌），用于「查看原文」 */
  originalMd: string
  conflict: ArticleUploadConflict | null
}

/** POST /api/admin/blog/articles/import-markdown 的请求体 */
export interface CommitUploadArticleRequest {
  filename: string
  title: string
  slug: string | null
  publishedAt: string | null
  categoryId: number | null
  categoryName: string | null
  tagIds: number[]
  tagNames: string[]
  visibility: Visibility
  summary: string
  coverNodeId: number | null
  coverUrl: string | null
  contentMd: string
  originalMd: string
  /** 冲突策略必填，后端不默认覆盖 */
  conflictStrategy: SlugConflictStrategy
  /** 分类 / 标签匹配不到时：create（默认）/ skip */
  taxonomyMissing: TaxonomyMissingStrategy
}

/** POST /api/admin/blog/articles/import-markdown 的响应 */
export interface CommitUploadArticleResponse {
  articleId: number
  slug: string
  overwritten: boolean
  warnings: string[]
}
