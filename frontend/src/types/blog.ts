import type {
  ArticleAdminSort,
  ArticleSort,
  ArticleSource,
  CoverWarning,
  TagColor,
  TagMatchMode,
} from './enums'
import type { Visibility } from './enums'

/**
 * 博客可见性
 *
 * ⚠️ 定义在 `types/enums.ts`（阶段一起草的），这里只 import 不重复定义 ——
 *    重复定义同名类型会产生两个互不兼容的联合类型。
 */
export type { Visibility } from './enums'

/**
 * 分页信息 —— 后端列表响应的分页字段
 *
 * ⚠️ **后端是平铺的**（阶段一契约 §1.4 的统一结构）：
 *    `{items, total, page, page_size}`。
 *
 *    后端初版曾用嵌套的 `pagination` 对象，已改回平铺 ——
 *    同一站点不该有两种分页口径，阶段二一直用的是平铺。
 *
 *    `totalPages` 由前端自己算（`Math.ceil(total / pageSize)`）——
 *    阶段一契约里没有这个字段。
 */
export interface BlogPagination {
  page: number
  pageSize: number
  total: number
}

/** 分类摘要（访客侧） */
export interface CategoryBrief {
  id: number
  name: string
  /** URL 别名。访客侧筛选用 slug 不用 id */
  slug: string
  description: string | null
  /** 排序值，越小越靠前 */
  sortOrder: number
  /** 分类封面最终地址。`null` = 现在显示不出来 */
  coverUrl: string | null
  /** 封面引用的网盘节点 ID */
  coverNodeId: number | null
  /** **公开**文章数。私有与草稿不计入 */
  articleCount: number
}

/** 后台侧分类 —— 在访客侧基础上多一个全部文章数 */
export interface CategoryAdmin extends CategoryBrief {
  /** 全部文章数（含 private + draft）。后台专用 */
  articleCountAll: number | null
}

/** 标签摘要（访客侧） */
export interface TagBrief {
  id: number
  name: string
  slug: string
  /** 预设色名。封闭枚举 */
  color: TagColor
  /** **公开**文章数 */
  articleCount: number
}

/** 后台侧标签 —— 在访客侧基础上多一个全部文章数 */
export interface TagAdmin extends TagBrief {
  articleCountAll: number | null
}

/**
 * 文章摘要 —— 访客与后台**同构**
 *
 * ⚠️ **后端用 `category_id` / `category_name` / `category_slug` 三个平铺字段**，
 *    不是嵌套的 `category` 对象 —— 这里保持与后端一致，前端自己组装成对象。
 */
export interface Article {
  id: number
  title: string
  slug: string
  summary: string
  /** 封面最终地址 —— 判据是这个字段，不是 `coverNodeId` */
  coverUrl: string | null
  /** 封面引用的网盘节点 ID。**可能是悬空引用** */
  coverNodeId: number | null
  /**
   * 所属分类。无分类时为 `null`。
   *
   * ⚠️ **嵌套对象**，不是三个平铺字段（契约 §2.3）。
   *    后端初版返回 `categoryId` / `categoryName` / `categorySlug` 三个平铺字段，
   *    已改成嵌套 —— 「无分类」用一个 `null` 表达比三个 `null` 干净。
   *
   * ⚠️ **不要与请求参数里的 `categoryId` 混淆** —— 那是「要挂到哪个分类」
   *    的输入，是平铺的数字；这里是「当前挂着哪个分类」的输出，是对象。
   */
  category: ArticleCategoryRef | null
  tags: TagBrief[]
  visibility: Visibility
  isTop: boolean
  viewCount: number
  publishedAt: string | null
  createdAt: string
  updatedAt: string
}

/** 文章上挂的分类引用 */
export interface ArticleCategoryRef {
  id: number
  name: string
  slug: string
}

/**
 * 文章详情（访客侧）
 *
 * ⚠️ **带 `prev` / `next`**（契约 B-47）—— 相邻信息放在详情响应里，少一次往返。
 *    独立接口 `GET /api/blog/articles/{id_or_slug}/neighbors` 仍然保留。
 */
export interface ArticleDetail extends Article {
  /** Markdown 原文。后端不渲染、不做 XSS 过滤 —— 由前端 `MarkdownView` 渲染 */
  contentMd: string
  /** 存储层的外部封面地址（管理员手填的）。与 `coverUrl` 是两回事 */
  coverExternalUrl: string | null
  /** 正文字数 */
  wordCount: number
  /** 预计阅读分钟数。服务端算，前端只显示 */
  readingMinutes: number
  /**
   * 乐观并发版本号
   *
   * ⚠️ **访客详情也带这个字段**（后端 `ArticleDetail` 是共用结构），
   *    但前端访客侧不使用它。
   */
  revision: number
  /**
   * 上一篇（按发布时间相邻）。
   *
   * **字段总是存在** —— 没有相邻时是 `null`，不是 `undefined`。
   *
   * ⚠️ 详情接口接受 `?category=<slug>` —— 给了就只在该分类内找相邻。
   *    显式给了不存在的分类 → 两个都是 `null`（不回退成全局相邻）。
   */
  prev: ArticleNeighbor | null
  /** 下一篇（按发布时间相邻） */
  next: ArticleNeighbor | null
}

/** 上一篇 / 下一篇的摘要 */
export interface ArticleNeighbor {
  id: number
  title: string
  slug: string
}

/** 上一篇 / 下一篇的响应 */
export interface NeighborArticles {
  prev: ArticleNeighbor | null
  next: ArticleNeighbor | null
}

/**
 * 文章详情（后台侧）—— 后台契约
 *
 * ⚠️ 后端用 `#[serde(flatten)]` 把文章详情摊平，所以字段与 `ArticleDetail` 相同，
 *    只多一个 `coverWarning`。
 */
export interface ArticleAdminDetail extends ArticleDetail {
  /** 封面异常提示。正常时为 `null` */
  coverWarning: CoverWarning
}

/* ---------------- 请求体 ---------------- */

/** 列表筛选参数 */
export interface BlogListQuery {
  page?: number
  pageSize?: number
  /** 分类 slug（不是 id） */
  category?: string
  /** 标签 slug 数组。api 层拼成逗号分隔的字符串 */
  tags?: string[]
  tagMode?: TagMatchMode
  sort?: ArticleSort
}

/** 搜索参数 */
export interface BlogSearchQuery extends BlogListQuery {
  /** 关键词。空关键词后端不报错，但结果为空 —— 前端不发这个请求 */
  q: string
}

/**
 * 后台文章列表查询
 *
 * ⚠️ **后台用 id，访客用 slug** —— 这是契约的有意差异。
 */
export interface BlogAdminListQuery {
  page?: number
  pageSize?: number
  /** 「显示草稿」开关。默认 false */
  includeDraft?: boolean
  /** 可见性筛选。`all` = 不筛 */
  visibility?: Visibility | 'all'
  /** 关键词。匹配标题 / 摘要 / 正文 */
  keyword?: string
  /** 分类 id */
  categoryId?: number
  /** 标签 id 数组 */
  tagIds?: number[]
  tagMode?: TagMatchMode
  sort?: ArticleAdminSort
  isTop?: boolean
}

/**
 * 创建文章
 *
 * ⚠️ **缺省可见性是 `draft`** —— 新建即发布太危险。
 */
export interface CreateArticleRequest {
  title: string
  slug?: string
  summary?: string
  contentMd?: string
  coverNodeId?: number | null
  /** 外部地址逃生舱 */
  coverUrl?: string | null
  categoryId?: number | null
  visibility?: Visibility
  tagIds?: number[]
  isTop?: boolean
  source?: ArticleSource
}

/**
 * 更新文章
 *
 * ⚠️ **PUT 是三态语义**：
 *
 * | 字段 | 不传 | 传 `null` | 传 `""` |
 * | --- | --- | --- | --- |
 * | `slug` | 不改 | —— | 后端保持原样（不重新生成） |
 * | `summary` | 不改 | —— | 后端保持原样 |
 * | `coverNodeId` | 不改 | 清除 | —— |
 * | `categoryId` | 不改 | 移出分类 | —— |
 * | `tagIds` | 不动标签 | —— | 全量替换 |
 *
 * ⚠️ **`revision` 必填** —— 乐观并发。
 */
export interface UpdateArticleRequest {
  title: string
  slug?: string
  summary?: string
  contentMd?: string
  coverNodeId?: number | null
  coverUrl?: string | null
  categoryId?: number | null
  visibility?: Visibility
  tagIds?: number[]
  isTop?: boolean
  /** **必填**。每次写入 +1 */
  revision: number
}

/** 可见性流转 */
export interface VisibilityChangeRequest {
  visibility: Visibility
  /** 可选。传了就检查并发，不传就强制执行 */
  revision?: number
}

/** 置顶切换 */
export interface SetArticleTopRequest {
  isTop: boolean
}

/**
 * 批量操作
 *
 * ⚠️ **后端是「部分失败」语义** —— 响应含 `missing_ids`（不存在的 ID）
 *    与 `affected`（实际处理数），**没有逐篇的失败明细**。
 */
export interface BatchArticleRequest {
  /** 1~100 个。超出报 40008 */
  articleIds: number[]
  action: 'delete' | 'set_visibility' | 'set_category' | 'set_tags'
  visibility?: Visibility
  /** `action = set_category` 时。省略 = 置为未分类 */
  categoryId?: number | null
  /** `action = set_tags` 时。`[]` = 清空标签 */
  tagIds?: number[]
}

/** 分类创建 / 更新 */
export interface CategoryRequest {
  name: string
  /** 留空 = 自动生成 */
  slug?: string
  /** 传 `null` = 清空 */
  description?: string | null
  sortOrder?: number
  /** 传 `null` = 清除封面 */
  coverNodeId?: number | null
}

/** 标签创建 / 更新 */
export interface TagRequest {
  name: string
  slug?: string
  color?: TagColor
}

/** 删除分类的策略 */
export interface DeleteCategoryRequest {
  /** `migrate` / `uncategorize` / `delete_articles` */
  strategy?: 'migrate' | 'uncategorize' | 'delete_articles'
  /** `strategy = migrate` 时必填 */
  targetCategoryId?: number
}

/** 删除标签的策略 */
export interface DeleteTagRequest {
  /** 默认 `'unbind'` */
  strategy?: 'unbind' | 'delete_articles'
}

/* ---------------- 响应体 ---------------- */

/** 访客文章列表 */
export interface BlogListResponse {
  items: Article[]
  pagination: BlogPagination
}

/** 访客分类列表 */
export interface CategoryListResponse {
  items: CategoryBrief[]
  total: number
}

/** 标签云响应 */
export interface TagCloudResponse {
  items: TagBrief[]
  /** 有公开文章的标签总数 */
  total: number
}

/** 搜索响应 */
export interface BlogSearchResponse {
  items: Article[]
  pagination: BlogPagination
  /**
   * 搜索模式 —— `'fts5'` = 走全文索引；`'like'` = FTS5 不可用的降级模式。
   * 前端**不据此改渲染逻辑**，只决定要不要显示一行提示。
   */
  searchMode: 'fts5' | 'like'
  /** 关键词回显 */
  keyword: string
}

/** 后台文章列表响应 */
export interface BlogAdminListResponse {
  items: Article[]
  pagination: BlogPagination
  /**
   * 四种可见性的文章数
   *
   * ⚠️ **与 `pagination.total` 是两个不同的数字**：
   * - `counts` 是「可见性档位的总量」，**不受** keyword / 分类 / 标签筛选影响
   * - `pagination.total` 是「当前筛选条件的命中数」，**受**筛选影响
   */
  counts: {
    all: number
    public: number
    private: number
    draft: number
  }
}

/**
 * 创建文章的响应
 *
 * ⚠️ 后端只回 `id` / `slug` / `revision` / `warnings`，
 *    **不回完整文章** —— 拿到 id 后要自己再 GET 一次详情。
 */
export interface ArticleCreateResponse {
  id: number
  slug: string
  revision: number
  /** 警告（如同名标签）。**不阻断操作** */
  warnings: string[]
}

/** 创建标签的响应 */
export interface TagCreateResponse {
  id: number
  slug: string
  warnings: string[]
}

/** 创建分类的响应 */
export interface CategoryCreateResponse {
  id: number
  slug: string
}

/** 通用操作结果 —— 删除 / 批量 */
export interface OperationResult {
  success: boolean
  /** 受影响的文章数 */
  affected: number
  /** 补充说明 */
  message: string | null
}

/** 批量操作的响应 */
export interface BatchArticleResponse {
  success: boolean
  /** 实际处理的文章数 */
  affected: number
  /** 请求里的文章总数 */
  requested: number
  /** 不存在的文章 ID */
  missingIds: number[]
}

/** 可见性流转的响应 */
export interface VisibilityChangeResponse {
  success: boolean
  id: number
  visibility: Visibility
  /** 是否写了发布时间 */
  publishedAtSet: boolean
  publishedAt: string | null
  revision: number
}

/** 置顶切换的响应 */
export interface ArticleTopResponse {
  success: boolean
  id: number
  isTop: boolean
  revision: number
}

/** 单篇阅读量清零的响应 */
export interface ResetViewCountResponse {
  success: boolean
  id: number
  /** 清零前的值 */
  previousCount: number
}

/** 全部阅读量清零的响应 */
export interface ResetAllViewCountResponse {
  success: boolean
  /** 被修改的行数 */
  affected: number
  /** 清零前的全部文章阅读量之和 */
  previousTotal: number
}

/** 删除分类的结果 */
export interface DeleteCategoryResponse {
  success: boolean
  categoryId: number
  /** 被影响的文章数（迁移 / 置空 / 删除，取决于策略） */
  affectedArticles: number
  /** 实际被删除的文章数（只有 `delete_articles` 策略非零） */
  deletedArticles: number
  strategy: string
}

/** 删除标签的结果 */
export interface DeleteTagResponse {
  success: boolean
  tagId: number
  /** 被解绑的文章数 */
  unboundArticles: number
  /** 实际被删除的文章数 */
  deletedArticles: number
  strategy: string
}

/** 删除分类的影响预检 */
export interface CategoryDeletePreview {
  category: CategoryBrief
  /** 会被影响到的文章数 */
  affectedArticles: number
  /** 受影响的文章摘要 */
  articles: ImpactArticle[]
  /**
   * 可用的处理策略
   *
   * ⚠️ **前端只渲染这里给的，不自己推导** —— 后端给什么就显示什么。
   */
  strategies: DeleteStrategyOption[]
  /** 是否存在其它分类（决定 `migrate` 是否可用） */
  hasOtherCategories: boolean
  /** 可迁移的目标分类 */
  migrateTargets: CategoryBrief[]
}

/** 删除标签的影响预检 */
export interface TagDeletePreview {
  tag: TagBrief
  affectedArticles: number
  articles: ImpactArticle[]
  strategies: DeleteStrategyOption[]
}

/** 可用的删除策略 */
export interface DeleteStrategyOption {
  /** 策略标识 */
  value: string
  /** 中文说明 —— 后端已给，前端直接显示 */
  label: string
}

/** 受影响文章的摘要 —— 标题是纯文本，前端必须用文本插值渲染 */
export interface ImpactArticle {
  id: number
  title: string
  visibility: Visibility
}
