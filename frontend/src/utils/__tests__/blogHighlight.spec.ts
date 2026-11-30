import { describe, expect, it } from 'vitest'
import { highlightText } from '@/utils/blogHighlight'

/**
 * 取出 HTML 里所有**真实标签**的名字
 *
 * ⚠️ 高亮会先转义原文再包 `<mark>`，所以原文里的 `<script>` 会变成
 *    `&lt;<mark>script</mark>&gt;` —— 用简单的 `<[^>]+>` 匹配会把
 *    跨过 `<mark>` 的片段也当成标签。要判断「哪些标签是真的」，
 *    得逐个扫描 `<` 后面的字母。
 */
function realTags(html: string): string[] {
  const names: string[] = []
  const re = /<([a-zA-Z][a-zA-Z0-9]*)/g
  let m = re.exec(html)
  while (m !== null) {
    names.push(m[1].toLowerCase())
    m = re.exec(html)
  }
  return names
}

describe('highlightText', () => {
  it('无关键词时原样转义返回', () => {
    expect(highlightText('hello', '')).toBe('hello')
    expect(highlightText('hello', '   ')).toBe('hello')
  })

  it('命中处包 <mark>', () => {
    expect(highlightText('Rust 与 Vue', 'rust')).toBe('<mark>Rust</mark> 与 Vue')
  })

  it('不区分大小写', () => {
    expect(highlightText('Rust', 'rust')).toBe('<mark>Rust</mark>')
    expect(highlightText('rust', 'RUST')).toBe('<mark>rust</mark>')
  })

  it('多个关键词（空格分隔）全部高亮', () => {
    const out = highlightText('Rust 和 Vue 都很棒', 'rust vue')
    expect(out).toBe('<mark>Rust</mark> 和 <mark>Vue</mark> 都很棒')
  })

  it('无命中原样返回', () => {
    expect(highlightText('hello world', 'zzz')).toBe('hello world')
  })

  describe('XSS 防护', () => {
    it('原文里的 script 标签被转义', () => {
      const out = highlightText('<script>alert(1)</script>', 'script')
      expect(out).not.toContain('<script>')
      // ⚠️ 转义先于高亮 —— 所以 `&lt;` 与 `<mark>` 是分开的
      expect(out).toContain('&lt;')
      expect(out).toContain('&gt;')
      // ⚠️ **唯一允许的真实标签是 mark** —— 这是 v-html 安全的前提
      expect(realTags(out)).toEqual(['mark', 'mark'])
    })

    it('关键词里的 script 不会变成标签', () => {
      const out = highlightText('hello', '<script>alert(1)</script>')
      expect(out).not.toContain('<script>')
      expect(realTags(out)).toEqual([])
    })

    it('img onerror 属性被转义', () => {
      const out = highlightText('<img src=x onerror=alert(1)>', 'img')
      expect(out).not.toContain('<img')
      expect(out).toContain('&lt;')
      // ⚠️ 只有 mark 是真实标签 —— onerror 没能逃出来
      expect(realTags(out)).toEqual(['mark'])
    })

    it('引号被转义 —— 不能逃出属性', () => {
      const out = highlightText('say "hi"', 'hi')
      expect(out).toContain('&quot;')
    })

    it('正则元字符按字面量匹配', () => {
      // `.` 不应匹配任意字符
      expect(highlightText('abc', 'a.c')).toBe('abc')
      expect(highlightText('a.c', 'a.c')).toBe('<mark>a.c</mark>')
    })

    it('amp 先转义，避免二次转义', () => {
      expect(highlightText('a & b', 'b')).toBe('a &amp; <mark>b</mark>')
    })
  })
})
