import { describe, expect, it } from 'vitest'
import {
  DEFAULT_PAGE_SIZE,
  buildBlogQuery,
  isCanonicalQuery,
  parseBlogFilters,
} from '@/utils/blogFilters'

describe('parseBlogFilters', () => {
  it('空 query 走全部默认值', () => {
    const f = parseBlogFilters({})
    expect(f).toEqual({
      category: null,
      tags: [],
      tagMode: 'and',
      sort: 'latest',
      page: 1,
      pageSize: DEFAULT_PAGE_SIZE,
    })
  })

  it('读取合法的全部参数', () => {
    const f = parseBlogFilters({
      cat: 'tech',
      tag: 'rust,vue',
      mode: 'or',
      sort: 'hot',
      page: '3',
      size: '50',
    })
    expect(f.category).toBe('tech')
    expect(f.tags).toEqual(['rust', 'vue'])
    expect(f.tagMode).toBe('or')
    expect(f.sort).toBe('hot')
    expect(f.page).toBe(3)
    expect(f.pageSize).toBe(50)
  })

  it('非法参数一律回退默认值', () => {
    const f = parseBlogFilters({
      cat: 'Tech!',
      tag: '!!!',
      mode: 'xor',
      sort: 'random',
      page: '-1',
      size: '33',
    })
    expect(f.category).toBeNull()
    expect(f.tags).toEqual([])
    expect(f.tagMode).toBe('and')
    expect(f.sort).toBe('latest')
    expect(f.page).toBe(1)
    expect(f.pageSize).toBe(DEFAULT_PAGE_SIZE)
  })

  it('page 非数字回退 1', () => {
    expect(parseBlogFilters({ page: 'abc' }).page).toBe(1)
    expect(parseBlogFilters({ page: '0' }).page).toBe(1)
    // ⚠️ 小数不能截断成 2 —— 非法值必须整个回退
    expect(parseBlogFilters({ page: '2.5' }).page).toBe(1)
    expect(parseBlogFilters({ page: '1e3' }).page).toBe(1)
  })

  it('部分非法的标签列表只丢掉非法的那几个', () => {
    expect(parseBlogFilters({ tag: 'rust,!!!,vue' }).tags).toEqual(['rust', 'vue'])
  })

  it('标签去重且保留顺序', () => {
    expect(parseBlogFilters({ tag: 'rust,vue,rust' }).tags).toEqual(['rust', 'vue'])
  })

  it('数组型 query 值不认（route.query 可能是数组）', () => {
    expect(parseBlogFilters({ cat: ['tech'] }).category).toBeNull()
    expect(parseBlogFilters({ tag: ['rust'] }).tags).toEqual([])
  })
})

describe('buildBlogQuery', () => {
  it('默认值全部省略', () => {
    const q = buildBlogQuery(parseBlogFilters({}))
    expect(q).toEqual({})
  })

  it('非默认排序 / 每页条数才写', () => {
    const f = parseBlogFilters({ sort: 'hot', size: '10' })
    expect(buildBlogQuery(f)).toEqual({ sort: 'hot', size: '10' })
  })

  it('mode 只在有标签时才写', () => {
    // 没有标签 —— mode 无意义，不写
    const noTags = parseBlogFilters({ mode: 'or' })
    expect(buildBlogQuery(noTags)).toEqual({})

    // 有标签且是 or —— 写
    const withTags = parseBlogFilters({ tag: 'rust', mode: 'or' })
    expect(buildBlogQuery(withTags)).toEqual({ tag: 'rust', mode: 'or' })

    // 有标签但是默认的 and —— 不写
    const andTags = parseBlogFilters({ tag: 'rust' })
    expect(buildBlogQuery(andTags)).toEqual({ tag: 'rust' })
  })

  it('keepPage=false 时页码不写进 URL', () => {
    const f = parseBlogFilters({ page: '5' })
    expect(buildBlogQuery(f)).toEqual({ page: '5' })
    expect(buildBlogQuery(f, { keepPage: false })).toEqual({})
  })

  it('第 1 页不写 page', () => {
    expect(buildBlogQuery(parseBlogFilters({}))).toEqual({})
  })
})

describe('isCanonicalQuery', () => {
  it('干净的 URL 判定为规范形式', () => {
    const query = { sort: 'hot' }
    expect(isCanonicalQuery(query, parseBlogFilters(query))).toBe(true)
  })

  it('带冗余默认值判定为不规范', () => {
    // sort=latest 是默认值 —— 应该被省略
    const query = { sort: 'latest' }
    expect(isCanonicalQuery(query, parseBlogFilters(query))).toBe(false)
  })

  it('带非法参数判定为不规范', () => {
    const query = { sort: 'nope' }
    expect(isCanonicalQuery(query, parseBlogFilters(query))).toBe(false)
  })

  it('不带标签却带 mode 判定为不规范', () => {
    const query = { mode: 'or' }
    expect(isCanonicalQuery(query, parseBlogFilters(query))).toBe(false)
  })

  it('不相关的参数（如 q）不影响判定', () => {
    // 搜索页的 q 不属于本模块跟踪的参数
    const query = { sort: 'hot', q: 'rust' }
    expect(isCanonicalQuery(query, parseBlogFilters(query))).toBe(true)
  })
})
