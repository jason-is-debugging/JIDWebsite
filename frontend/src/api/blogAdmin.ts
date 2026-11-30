import { http } from '@/api/client'
import type {
  ArticleAdminDetail,
  ArticleCreateResponse,
  ArticleTopResponse,
  BatchArticleRequest,
  BatchArticleResponse,
  BlogAdminListQuery,
  BlogAdminListResponse,
  CategoryAdmin,
  CategoryCreateResponse,
  CategoryDeletePreview,
  CategoryRequest,
  CreateArticleRequest,
  DeleteCategoryRequest,
  DeleteCategoryResponse,
  DeleteTagRequest,
  DeleteTagResponse,
  OperationResult,
  ResetAllViewCountResponse,
  ResetViewCountResponse,
  TagAdmin,
  TagCreateResponse,
  TagDeletePreview,
  TagRequest,
  UpdateArticleRequest,
  VisibilityChangeRequest,
  VisibilityChangeResponse,
} from '@/types/blog'

/**
 * 后台侧博客接口
 *
 * 全部需要管理员身份。响应类型与访客侧不同 —— 详情多 `revision` 与 `coverWarning`，
 * 分类 / 标签多 `articleCountAll`。
 */

/** GET /api/admin/blog/articles —— 后台文章列表 */
export async function getAdminArticles(
  query: BlogAdminListQuery = {},
): Promise<BlogAdminListResponse> {
  return http.get<never, BlogAdminListResponse>('/admin/blog/articles', {
    params: {
      page: query.page,
      page_size: query.pageSize,
      include_draft: query.includeDraft,
      visibility: query.visibility,
      keyword: query.keyword,
      // ⚠️ **后台用 id**，访客用 slug —— 契约的有意差异
      category_id: query.categoryId,
      tag_ids: query.tagIds && query.tagIds.length > 0 ? query.tagIds.join(',') : undefined,
      tag_mode: query.tagMode,
      sort: query.sort,
      is_top: query.isTop,
    },
  })
}

/** GET /api/admin/blog/articles/{id} —— 后台详情 */
export async function getAdminArticle(id: number): Promise<ArticleAdminDetail> {
  return http.get<never, ArticleAdminDetail>(`/admin/blog/articles/${id}`)
}

/**
 * POST /api/admin/blog/articles —— 创建文章
 *
 * ⚠️ **缺省可见性是 `draft`** —— 新建即发布太危险。
 * ⚠️ 响应只回 `id` / `slug` / `revision` / `warnings`，**不回完整文章** ——
 *    拿到 id 后要自己再 GET 一次详情。
 */
export async function createArticle(
  req: CreateArticleRequest,
): Promise<ArticleCreateResponse> {
  return http.post<never, ArticleCreateResponse>('/admin/blog/articles', req)
}

/**
 * PUT /api/admin/blog/articles/{id} —— 更新文章
 *
 * ⚠️ **`revision` 必填** —— 乐观并发。不匹配报 40005。
 * ⚠️ **三态语义**：不传 = 不改；传 null = 清除。
 */
export async function updateArticle(
  id: number,
  req: UpdateArticleRequest,
): Promise<ArticleAdminDetail> {
  return http.put<never, ArticleAdminDetail>(`/admin/blog/articles/${id}`, req)
}

/** DELETE /api/admin/blog/articles/{id} —— 删除文章 */
export async function deleteArticle(id: number): Promise<OperationResult> {
  return http.delete<never, OperationResult>(`/admin/blog/articles/${id}`)
}

/**
 * POST /api/admin/blog/articles/batch —— 批量操作
 *
 * ⚠️ **超过 100 篇报 40008** —— 超限明确报错，不截断。
 */
export async function batchArticles(req: BatchArticleRequest): Promise<BatchArticleResponse> {
  return http.post<never, BatchArticleResponse>('/admin/blog/articles/batch', req)
}

/**
 * PUT /api/admin/blog/articles/{id}/visibility —— 可见性流转
 *
 * ⚠️ `revision` **可选** —— 传了就检查并发，不传就强制执行。
 */
export async function changeArticleVisibility(
  id: number,
  req: VisibilityChangeRequest,
): Promise<VisibilityChangeResponse> {
  return http.put<never, VisibilityChangeResponse>(
    `/admin/blog/articles/${id}/visibility`,
    req,
  )
}

/** PUT /api/admin/blog/articles/{id}/top —— 置顶切换 */
export async function setArticleTop(
  id: number,
  req: { isTop: boolean },
): Promise<ArticleTopResponse> {
  return http.put<never, ArticleTopResponse>(`/admin/blog/articles/${id}/top`, req)
}

/** POST /api/admin/blog/articles/{id}/views/reset —— 单篇阅读量清零 */
export async function resetArticleViewCount(id: number): Promise<ResetViewCountResponse> {
  return http.post<never, ResetViewCountResponse>(`/admin/blog/articles/${id}/views/reset`)
}

/** POST /api/admin/blog/articles/views/reset —— 全部阅读量清零 */
export async function resetAllViewCounts(): Promise<ResetAllViewCountResponse> {
  return http.post<never, ResetAllViewCountResponse>('/admin/blog/articles/views/reset')
}

/** GET /api/admin/blog/categories —— 后台分类列表 */
export async function getAdminCategories(): Promise<CategoryAdmin[]> {
  const res = await http.get<never, { items: CategoryAdmin[]; total: number }>(
    '/admin/blog/categories',
  )
  return res.items
}

/** POST /api/admin/blog/categories —— 创建分类 */
export async function createCategory(req: CategoryRequest): Promise<CategoryCreateResponse> {
  return http.post<never, CategoryCreateResponse>('/admin/blog/categories', req)
}

/** PUT /api/admin/blog/categories/{id} —— 更新分类 */
export async function updateCategory(
  id: number,
  req: CategoryRequest,
): Promise<CategoryAdmin> {
  return http.put<never, CategoryAdmin>(`/admin/blog/categories/${id}`, req)
}

/**
 * DELETE /api/admin/blog/categories/{id} —— 删除分类
 *
 * ⚠️ **策略走 query 参数**，不是请求体。
 */
export async function deleteCategory(
  id: number,
  req: DeleteCategoryRequest = {},
): Promise<DeleteCategoryResponse> {
  return http.delete<never, DeleteCategoryResponse>(`/admin/blog/categories/${id}`, {
    params: {
      strategy: req.strategy,
      target_category_id: req.targetCategoryId,
    },
  })
}

/**
 * GET /api/admin/blog/categories/{id}/delete-preview —— 删除分类的影响预检
 *
 * ⚠️ **这是「读」的接口** —— 打开删除确认框时调一次。
 * ⚠️ **策略选项由后端给** —— 前端只渲染 `strategies`，不自己推导。
 */
export async function getCategoryDeletePreview(id: number): Promise<CategoryDeletePreview> {
  return http.get<never, CategoryDeletePreview>(`/admin/blog/categories/${id}/delete-preview`)
}

/** GET /api/admin/blog/tags —— 后台标签列表（含 0 篇的标签） */
export async function getAdminTags(): Promise<TagAdmin[]> {
  const res = await http.get<never, { items: TagAdmin[]; total: number }>('/admin/blog/tags')
  return res.items
}

/**
 * POST /api/admin/blog/tags —— 创建标签
 *
 * ⚠️ **同名标签不报错** —— 响应的 `warnings` 里带提示，**不阻断操作**。
 */
export async function createTag(req: TagRequest): Promise<TagCreateResponse> {
  return http.post<never, TagCreateResponse>('/admin/blog/tags', req)
}

/** PUT /api/admin/blog/tags/{id} —— 更新标签 */
export async function updateTag(id: number, req: TagRequest): Promise<TagAdmin> {
  return http.put<never, TagAdmin>(`/admin/blog/tags/${id}`, req)
}

/** DELETE /api/admin/blog/tags/{id} —— 删除标签 */
export async function deleteTag(
  id: number,
  req: DeleteTagRequest = {},
): Promise<DeleteTagResponse> {
  return http.delete<never, DeleteTagResponse>(`/admin/blog/tags/${id}`, {
    params: { strategy: req.strategy },
  })
}

/** GET /api/admin/blog/tags/{id}/delete-preview —— 删除标签的影响预检 */
export async function getTagDeletePreview(id: number): Promise<TagDeletePreview> {
  return http.get<never, TagDeletePreview>(`/admin/blog/tags/${id}/delete-preview`)
}
