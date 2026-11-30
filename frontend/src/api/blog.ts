import { http } from '@/api/client'
import { resolveApiPath } from '@/api/drive'
import type {
  Article,
  ArticleDetail,
  BlogListQuery,
  BlogListResponse,
  BlogSearchQuery,
  BlogSearchResponse,
  CategoryBrief,
  CategoryListResponse,
  NeighborArticles,
  TagBrief,
  TagCloudResponse,
} from '@/types/blog'

/**
 * 访客侧博客接口
 *
 * ⚠️ **与后台侧分成两个文件** —— 认证要求不同、响应类型不同。
 *    分开后读代码能一眼看出哪些接口要鉴权。
 */

/**
 * GET /api/blog/articles —— 访客文章列表
 *
 * ⚠️ **筛选值用 slug 不用 id**：`category=tech`、`tags=rust,vue`。
 * ⚠️ **访客侧不接受 `visibility`** —— 游客只能看到 public，前端**不要传**。
 */
export async function getPublicArticles(query: BlogListQuery = {}): Promise<BlogListResponse> {
  return http.get<never, BlogListResponse>('/blog/articles', {
    params: {
      page: query.page,
      page_size: query.pageSize,
      category: query.category,
      // ⚠️ 标签是逗号分隔的字符串，不是数组
      tags: query.tags && query.tags.length > 0 ? query.tags.join(',') : undefined,
      tag_mode: query.tagMode,
      sort: query.sort,
    },
  })
}

/**
 * GET /api/blog/articles/{idOrSlug} —— 文章详情
 *
 * ⚠️ **纯数字按 id 查，其余按 slug 查**。前端**永远传 slug**。
 * ⚠️ **三种 404 完全一致**（不存在 / private / draft）——
 *    前端显示「文章不存在」，**不能**显示「权限不足」（泄露存在性）。
 */
export async function getPublicArticle(idOrSlug: string): Promise<ArticleDetail> {
  return http.get<never, ArticleDetail>(`/blog/articles/${encodeURIComponent(idOrSlug)}`)
}

/**
 * GET /api/blog/articles/{idOrSlug}/neighbors —— 上一篇 / 下一篇
 *
 * ⚠️ **必须单独调** —— 访客详情响应**不含** `prev` / `next`。
 * @param category 限定在某个分类内找相邻文章（分类 slug）。省略 = 全局
 */
export async function getPublicNeighbors(
  idOrSlug: string,
  category?: string,
): Promise<NeighborArticles> {
  return http.get<never, NeighborArticles>(
    `/blog/articles/${encodeURIComponent(idOrSlug)}/neighbors`,
    {
      params: { category },
    },
  )
}

/**
 * GET /api/blog/categories —— 分类列表
 *
 * ⚠️ **`article_count` 为 0 的分类也返回** —— 分类是导航结构。
 */
export async function getPublicCategories(): Promise<CategoryBrief[]> {
  const res = await http.get<never, CategoryListResponse>('/blog/categories')
  return res.items
}

/**
 * GET /api/blog/tags —— 标签云
 *
 * ⚠️ **0 篇的标签不返回** —— 空标签对访客没有意义。
 * ⚠️ 后端**不接受** `limit` 参数 —— 一次返回全部，前端自己决定显示多少。
 */
export async function getPublicTags(): Promise<TagCloudResponse> {
  return http.get<never, TagCloudResponse>('/blog/tags')
}

/**
 * GET /api/blog/search —— 检索
 *
 * ⚠️ **响应含 `search_mode`** —— `'fts5'` 或 `'like'`（降级模式）。
 *    前端不据此改渲染逻辑，只决定要不要显示一行提示。
 */
export async function searchArticles(query: BlogSearchQuery): Promise<BlogSearchResponse> {
  return http.get<never, BlogSearchResponse>('/blog/search', {
    params: {
      q: query.q,
      page: query.page,
      page_size: query.pageSize,
      category: query.category,
      tags: query.tags && query.tags.length > 0 ? query.tags.join(',') : undefined,
      tag_mode: query.tagMode,
      sort: query.sort,
    },
  })
}

/**
 * 封面地址 → 可用的 URL
 *
 * ⚠️ **后端返回的 `cover_url` 已含 `/api` 前缀**（形如 `/api/drive/files/7/content`）——
 *    再拼 baseURL 会变成 `/api/api/drive/...` → 404。
 *    与阶段二的 `download_url` 是同一个坑。
 */
export function resolveCoverUrl(coverUrl: string | null): string | null {
  if (coverUrl === null) return null
  return resolveApiPath(coverUrl)
}

/**
 * 外部封面地址的协议白名单
 *
 * ⚠️ **后端已经限了 http/https**，但外部地址是管理员填的、却展示给访客 ——
 *    存储型 XSS 的风险面。前端**再校验一次**，不通过就不渲染 `<img>`。
 *
 * ⚠️ **站内相对路径（`/api/...`）不走这个校验** —— 它是后端算出来的，可信。
 */
export function isSafeCoverUrl(url: string): boolean {
  if (url.startsWith('/')) return true
  return /^https?:\/\//i.test(url)
}

/** 把文章列表条目组装成带分类对象的形式 —— 方便组件直接渲染 */
export function toArticleCategory(article: Article): {
  id: number
  name: string
  slug: string
} | null {
  if (article.categoryId === null || article.categorySlug === null) return null
  return {
    id: article.categoryId,
    name: article.categoryName ?? '',
    slug: article.categorySlug,
  }
}

/** 标签云的条目类型别名 —— 组件里用起来更顺 */
export type { TagBrief }
