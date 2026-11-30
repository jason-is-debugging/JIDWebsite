import type { ArticleSort, TagMatchMode } from '@/types/enums'

/**
 * 博客列表 / 搜索页的筛选状态
 *
 * ⚠️ **这是 URL query 的解析结果，不是独立的 store** ——
 *    唯一真相源是 URL，本对象每次都是重新算出来的。
 */
export interface BlogFilters {
  /** 分类 slug。`null` = 不按分类筛 */
  category: string | null
  /** 标签 slug 数组。空数组 = 不按标签筛 */
  tags: string[]
  /** 标签组合模式。默认 `'and'` */
  tagMode: TagMatchMode
  sort: ArticleSort
  page: number
  pageSize: number
}

/** URL 里允许的每页条数 */
export const PAGE_SIZE_OPTIONS = [10, 20, 50] as const

/** 默认每页条数 */
export const DEFAULT_PAGE_SIZE = 20

/** 允许的排序值 */
const SORTS: readonly ArticleSort[] = ['latest', 'oldest', 'hot']

/** 允许的标签模式 */
const TAG_MODES: readonly TagMatchMode[] = ['and', 'or']

/**
 * 解析 URL query → 筛选状态
 *
 * ⚠️ **非法参数一律用默认值** —— 解析完之后调用方负责把 URL 改写成合法形式
 *    （`replace` 不是 `push`）。
 *
 * @param query `route.query`（值可能是 `string | string[] | null | undefined`）
 */
export function parseBlogFilters(query: Record<string, unknown>): BlogFilters {
  return {
    category: parseSlug(query.cat),
    tags: parseSlugList(query.tag),
    tagMode: parseTagMode(query.mode),
    sort: parseSort(query.sort),
    page: parsePositiveInt(query.page, 1),
    pageSize: parsePageSize(query.size),
  }
}

/**
 * 筛选状态 → URL query
 *
 * ⚠️ **默认值省略** —— `sort=latest` 不写进 URL，URL 才干净。
 * ⚠️ **`mode` 只在有 `tag` 时才写** —— 不带 `tag` 时 `mode` 无意义。
 *
 * @param filters 筛选状态
 * @param opts.keepPage 是否保留页码。**改筛选条件时传 false**（页码重置为 1）
 */
export function buildBlogQuery(
  filters: BlogFilters,
  opts: { keepPage?: boolean } = {},
): Record<string, string> {
  const result: Record<string, string> = {}

  if (filters.category !== null) result.cat = filters.category
  if (filters.tags.length > 0) result.tag = filters.tags.join(',')
  // ⚠️ mode 只在有标签时写，且只在非默认值时写
  if (filters.tags.length > 0 && filters.tagMode !== 'and') result.mode = filters.tagMode
  if (filters.sort !== 'latest') result.sort = filters.sort
  if (opts.keepPage !== false && filters.page > 1) result.page = String(filters.page)
  if (filters.pageSize !== DEFAULT_PAGE_SIZE) result.size = String(filters.pageSize)

  return result
}

/**
 * 判断当前 URL 是否已经是「合法形式」
 *
 * ⚠️ **用于「非法参数 → 改写 URL」**：解析出来的状态与 URL 里的原始 query
 *    不一致时，说明 URL 有冗余或非法参数，需要 `router.replace` 成干净的形式。
 */
export function isCanonicalQuery(query: Record<string, unknown>, filters: BlogFilters): boolean {
  const expected = buildBlogQuery(filters, { keepPage: true })
  const actualKeys = Object.keys(query).filter((k) => k in TRACKED_KEYS)
  if (actualKeys.length !== Object.keys(expected).length) return false
  return actualKeys.every((k) => query[k] === expected[k])
}

/** URL 里本模块关心的参数名 */
const TRACKED_KEYS: Record<string, true> = {
  cat: true,
  tag: true,
  mode: true,
  sort: true,
  page: true,
  size: true,
}

/* ---------------- 内部解析辅助 ---------------- */

/**
 * 解析 slug —— 非空字符串且字符集合法才认
 *
 * ⚠️ slug 字符集是 `[a-z0-9-]` —— 其它字符直接判非法。
 */
function parseSlug(raw: unknown): string | null {
  if (typeof raw !== 'string') return null
  const trimmed = raw.trim()
  if (trimmed === '') return null
  if (!/^[a-z0-9-]+$/.test(trimmed)) return null
  return trimmed
}

/** 解析逗号分隔的 slug 列表 */
function parseSlugList(raw: unknown): string[] {
  if (typeof raw !== 'string') return []
  const parts = raw.split(',')
  const result: string[] = []
  const seen = new Set<string>()
  for (const part of parts) {
    const slug = parseSlug(part)
    // ⚠️ 去重 —— 同一个标签写两次没有意义
    if (slug !== null && !seen.has(slug)) {
      seen.add(slug)
      result.push(slug)
    }
  }
  return result
}

/**
 * 解析正整数 —— 非法用默认值
 *
 * ⚠️ **用 `Number()` 而不是 `parseInt()`** —— `parseInt('2.5')` 会截断成 2，
 *    那样 `page=2.5` 会被当成第 2 页，URL 里的非法值就"悄悄生效"了。
 */
function parsePositiveInt(raw: unknown, fallback: number): number {
  if (typeof raw !== 'string') return fallback
  // ⚠️ 拒绝 '2.5' / '1e3' / ' 2 ' 这类 —— Number() 对空串会返回 0
  if (!/^\d+$/.test(raw.trim())) return fallback
  const n = Number(raw.trim())
  if (!Number.isSafeInteger(n) || n < 1) return fallback
  return n
}

/** 解析每页条数 —— 必须是 10 / 20 / 50 之一 */
function parsePageSize(raw: unknown): number {
  const n = parsePositiveInt(raw, DEFAULT_PAGE_SIZE)
  return (PAGE_SIZE_OPTIONS as readonly number[]).includes(n) ? n : DEFAULT_PAGE_SIZE
}

/** 解析排序 */
function parseSort(raw: unknown): ArticleSort {
  if (typeof raw === 'string' && (SORTS as readonly string[]).includes(raw)) {
    return raw as ArticleSort
  }
  return 'latest'
}

/** 解析标签模式 */
function parseTagMode(raw: unknown): TagMatchMode {
  if (typeof raw === 'string' && (TAG_MODES as readonly string[]).includes(raw)) {
    return raw as TagMatchMode
  }
  return 'and'
}
