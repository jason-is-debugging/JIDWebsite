import { describe, expect, it } from 'vitest'
import {
  toCamelCaseKey,
  toCamelCaseKeys,
  toSnakeCaseBody,
  toSnakeCaseKey,
  toSnakeCaseKeys,
} from '@/utils/case'

/**
 * 键名转换自测 —— 契约 §1.8
 *
 * 重点验证三条硬规则：
 *   1. `about_md` 正文里的下划线不被误伤
 *   2. `errors[].field` 不被转换
 *   3. 值不被转换
 */

describe('键名转换 —— 契约 §1.8', () => {
  describe('单键名', () => {
    it('snake_case → camelCase', () => {
      expect(toCamelCaseKey('site_name')).toBe('siteName')
      expect(toCamelCaseKey('logo_url')).toBe('logoUrl')
      expect(toCamelCaseKey('about_md')).toBe('aboutMd')
      expect(toCamelCaseKey('social_links')).toBe('socialLinks')
      expect(toCamelCaseKey('sort_order')).toBe('sortOrder')
      expect(toCamelCaseKey('show_blog')).toBe('showBlog')
      expect(toCamelCaseKey('password_confirm')).toBe('passwordConfirm')
      expect(toCamelCaseKey('web_setup_available')).toBe('webSetupAvailable')
      expect(toCamelCaseKey('has_unpublished_changes')).toBe('hasUnpublishedChanges')
    })

    it('已经是 camelCase 的键名原样返回', () => {
      expect(toCamelCaseKey('siteName')).toBe('siteName')
      expect(toCamelCaseKey('id')).toBe('id')
      expect(toCamelCaseKey('name')).toBe('name')
    })

    it('camelCase → snake_case', () => {
      expect(toSnakeCaseKey('siteName')).toBe('site_name')
      expect(toSnakeCaseKey('passwordConfirm')).toBe('password_confirm')
      expect(toSnakeCaseKey('webSetupAvailable')).toBe('web_setup_available')
      expect(toSnakeCaseKey('hasUnpublishedChanges')).toBe('has_unpublished_changes')
    })

    it('已经是 snake_case 的键名转回不变（幂等）', () => {
      expect(toSnakeCaseKey('site_name')).toBe('site_name')
      expect(toSnakeCaseKey('id')).toBe('id')
    })
  })

  describe('硬规则 1：正文里的下划线不被误伤', () => {
    it('about_md 正文里的 snake_case 字符串值原样保留', () => {
      const raw = {
        site_name: '我的站点',
        about_md: '这里写 some_var_name 和 another_one_name，还有 __init__ 方法',
      }
      const converted = toCamelCaseKeys<Record<string, unknown>>(raw) as Record<string, unknown>

      expect(converted.aboutMd).toBe(
        '这里写 some_var_name 和 another_one_name，还有 __init__ 方法',
      )
      // 键名转了
      expect(converted.siteName).toBe('我的站点')
      expect(Object.keys(converted)).toEqual(['siteName', 'aboutMd'])
    })
  })

  describe('硬规则 2：errors[].field 不被转换', () => {
    it('errors 数组整体豁免', () => {
      const raw = {
        code: 10003,
        message: '校验失败',
        errors: [
          { field: 'social_links[2].url', message: '链接格式不正确' },
          { field: 'home.blog_count', message: '条数超出范围' },
          { field: 'email', message: '邮箱格式不正确' },
        ],
      }
      const converted = toCamelCaseKeys<Record<string, unknown>>(raw) as {
        errors: { field: string; message: string }[]
      }

      // field 保持后端原始点号路径
      expect(converted.errors[0].field).toBe('social_links[2].url')
      expect(converted.errors[1].field).toBe('home.blog_count')
      expect(converted.errors[2].field).toBe('email')
      expect(converted.errors[0].message).toBe('链接格式不正确')
    })

    it('契约里出现的几条真实路径都不被转换', () => {
      const raw = {
        errors: [
          { field: 'social_links[2].url', message: 'a' },
          { field: 'home.blog_count', message: 'b' },
        ],
      }
      const converted = toCamelCaseKeys<Record<string, unknown>>(raw) as {
        errors: { field: string }[]
      }
      const fields = converted.errors.map((e) => e.field)
      expect(fields).not.toContain('socialLinks[2].url')
      expect(fields).not.toContain('home.blogCount')
    })
  })

  describe('硬规则 3：值不被转换', () => {
    it('各种类型的值原样保留', () => {
      const raw = {
        site_name: 'site_name_in_value',
        slogan: 'A_B_C',
        blog_count: 5,
        published_at: null,
        logo_url: '/api/site-assets/2026/11/27/sa_xxx.png',
        email: 'some_one@example.com',
        enabled: true,
      }
      const converted = toCamelCaseKeys<Record<string, unknown>>(raw) as Record<string, unknown>

      expect(converted.siteName).toBe('site_name_in_value')
      expect(converted.slogan).toBe('A_B_C')
      expect(converted.blogCount).toBe(5)
      expect(converted.publishedAt).toBeNull()
      expect(converted.logoUrl).toBe('/api/site-assets/2026/11/27/sa_xxx.png')
      expect(converted.email).toBe('some_one@example.com')
      expect(converted.enabled).toBe(true)
    })
  })

  describe('递归', () => {
    it('嵌套对象与数组元素都转', () => {
      const raw = {
        home: {
          show_blog: true,
          show_drive: false,
          blog_count: 5,
          drive_count: 3,
        },
        social_links: [
          { id: 'sl_abc', name: 'GitHub', kind: 'github', url: 'https://x.com', sort_order: 1 },
          { id: 'sl_def', name: 'Email', kind: 'email', url: 'mailto:a@b.c', sort_order: 2 },
        ],
      }
      const converted = toCamelCaseKeys<Record<string, unknown>>(raw) as {
        home: Record<string, unknown>
        socialLinks: { id: string; sortOrder: number }[]
      }

      expect(converted.home.showBlog).toBe(true)
      expect(converted.home.driveCount).toBe(3)
      expect(converted.socialLinks[0].sortOrder).toBe(1)
      expect(converted.socialLinks[1].sortOrder).toBe(2)
      // id 是单词，不变
      expect(converted.socialLinks[0].id).toBe('sl_abc')
    })

    it('请求方向同样递归', () => {
      const raw = {
        siteName: '我的站点',
        aboutMd: '正文',
        home: { showBlog: true, blogCount: 5 },
        socialLinks: [{ id: 'sl_abc', sortOrder: 1, name: 'GitHub' }],
      }
      const converted = toSnakeCaseKeys<Record<string, unknown>>(raw) as {
        site_name: string
        about_md: string
        home: Record<string, unknown>
        social_links: { id: string; sort_order: number }[]
      }

      expect(converted.site_name).toBe('我的站点')
      expect(converted.about_md).toBe('正文')
      expect(converted.home.show_blog).toBe(true)
      expect(converted.home.blog_count).toBe(5)
      expect(converted.social_links[0].sort_order).toBe(1)
      expect(converted.social_links[0].id).toBe('sl_abc')
    })
  })

  describe('边界', () => {
    it('null / undefined / 原始值原样返回', () => {
      expect(toCamelCaseKeys(null)).toBeNull()
      expect(toCamelCaseKeys(undefined)).toBeUndefined()
      expect(toCamelCaseKeys(42)).toBe(42)
      expect(toCamelCaseKeys('a_b')).toBe('a_b')
    })

    it('空数组与空对象', () => {
      expect(toCamelCaseKeys([])).toEqual([])
      expect(toCamelCaseKeys({})).toEqual({})
    })

    it('Date 等非普通对象不被拆解', () => {
      const date = new Date('2026-11-27T00:00:00Z')
      const converted = toCamelCaseKeys<Record<string, unknown>>({ created_at: date }) as {
        createdAt: Date
      }
      expect(converted.createdAt).toBe(date)
      expect(converted.createdAt).toBeInstanceOf(Date)
    })

    it('双向转换幂等：snake → camel → snake 还原', () => {
      const raw = {
        site_name: 'x',
        home_show_blog: true,
        social_links: [{ sort_order: 1 }],
      }
      const round = toSnakeCaseKeys<Record<string, unknown>>(
        toCamelCaseKeys<Record<string, unknown>>(raw),
      ) as Record<string, unknown>
      expect(round).toEqual(raw)
    })
  })
})

/**
 * 请求体 camelCase → snake_case
 *
 * ⚠️ 锁定一个容易漏的地方：**数组元素里的对象也要转**。
 *
 * 批量设置权限的请求体是 `{ nodeIds: number[], permission }` ——
 * nodeIds 是数字数组，本身不需要转。但如果将来有
 * `{ items: [{ parentId: 1 }] }` 这种结构，只转顶层就会漏掉。
 */
describe('请求体 camelCase → snake_case', () => {
  it('顶层字段转换', () => {
    expect(toSnakeCaseBody({ parentId: 3, name: 'a' })).toEqual({ parent_id: 3, name: 'a' })
  })

  it('批量权限的 nodeIds 数组保持原样', () => {
    expect(toSnakeCaseBody({ nodeIds: [1, 2, 3], permission: 'private' })).toEqual({
      node_ids: [1, 2, 3],
      permission: 'private',
    })
  })

  it('数组里的对象也要转', () => {
    expect(toSnakeCaseBody({ items: [{ parentId: 1, nodeId: 2 }] })).toEqual({
      items: [{ parent_id: 1, node_id: 2 }],
    })
  })

  it('嵌套对象也要转', () => {
    expect(toSnakeCaseBody({ outer: { innerKey: { deepKey: 1 } } })).toEqual({
      outer: { inner_key: { deep_key: 1 } },
    })
  })
})
