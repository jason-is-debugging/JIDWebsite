import { describe, it, expect } from 'vitest'
import { renderMarkdown, sanitizeHtml } from '../markdownPipeline'
import { highlightCode } from '../highlighter'

/**
 * Markdown 渲染的 XSS 防护回归
 *
 * 这些用例锁的是**实际净化后的 HTML**，不是「没报错」。
 * 每条都对应一个具体的攻击向量，改配置时必须重新验证。
 */
describe('Markdown 渲染净化', () => {
  describe('协议过滤', () => {
    it('markdown 链接语法里的 javascript: 不会被解析成可点击链接', () => {
      // markdown-it 自己就会拒绝非法协议 —— 输出是纯文本，连 <a> 都不生成。
      // 这比"生成了 <a> 再被净化掉"更安全，所以断言的是"没有 <a> 标签"
      const out = renderMarkdown('[x](javascript:alert(1))').html
      expect(out).not.toContain('<a')
      expect(out).not.toContain('href')
    })

    it('markdown 链接语法里的 data: 不会被解析成图片', () => {
      const out = renderMarkdown('![x](data:image/svg+xml;base64,PHN2Zz48c2NyaXB0Pg==)').html
      expect(out).not.toContain('<img')
      expect(out).not.toContain('src=')
    })

    it('markdown 链接语法里的 data: text/html 不会被解析成图片', () => {
      const out = renderMarkdown('![x](data:text/html;base64,PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==)').html
      expect(out).not.toContain('<img')
    })

    it('原始 HTML 里的 javascript: href 被净化掉', () => {
      // markdown-it 的 html:true 允许直接写 HTML —— 这才是能穿透的路径
      const out = renderMarkdown('<a href="javascript:alert(1)">x</a>').html
      expect(out).not.toContain('javascript:')
      expect(out).toContain('<a')
    })

    it('原始 HTML 里的 data: URI 的 img 被净化掉', () => {
      // data:image/svg+xml 解码后是 <svg><script>alert(1)</script></svg>
      const svg = 'data:image/svg+xml;base64,PHN2Zz48c2NyaXB0Pg=='
      const out = renderMarkdown(`<img src="${svg}">`).html
      expect(out).not.toContain('data:')
    })

    it('原始 HTML 里的 data: URI 的 video / audio / source 被净化掉', () => {
      const out = renderMarkdown(
        '<video src="data:text/html,x"></video><audio src="data:text/html,y"></audio><source src="data:text/html,z">',
      ).html
      expect(out).not.toContain('data:')
    })

    it('原始 HTML 里的 data: text/html 被净化掉', () => {
      const out = renderMarkdown('<img src="data:text/html;base64,PHNjcmlwdD4=">').html
      expect(out).not.toContain('data:')
    })

    it('保留正常的 https 图片', () => {
      const out = renderMarkdown('![alt](https://example.com/a.png)').html
      expect(out).toContain('src="https://example.com/a.png"')
      expect(out).toContain('alt="alt"')
    })

    it('保留站内相对路径图片', () => {
      const out = renderMarkdown('![alt](/api/site-assets/2026/11/27/sa_0123456789abcdef.png)').html
      expect(out).toContain('/api/site-assets/2026/11/27/sa_0123456789abcdef.png')
    })
  })

  describe('标签与属性过滤', () => {
    it('拦掉 script 标签', () => {
      const out = renderMarkdown('<script>alert(1)</script>').html
      expect(out).not.toContain('<script')
      expect(out).not.toContain('alert(1)')
    })

    it('拦掉 iframe / object / embed', () => {
      const out = renderMarkdown(
        '<iframe src="https://evil.com"></iframe><object></object><embed>',
      ).html
      expect(out).not.toContain('<iframe')
      expect(out).not.toContain('<object')
      expect(out).not.toContain('<embed')
    })

    it('拦掉 on* 事件属性', () => {
      const out = renderMarkdown('<img src="x" onerror="alert(1)">').html
      expect(out).not.toContain('onerror')
      expect(out).not.toContain('alert(1)')
    })

    it('拦掉 onclick', () => {
      const out = renderMarkdown('<div onclick="alert(1)">x</div>').html
      expect(out).not.toContain('onclick')
    })
  })

  describe('target / rel 处理', () => {
    it('target=_blank 的链接自动带上 rel=noopener noreferrer', () => {
      const out = renderMarkdown('<a href="https://x.com" target="_blank">x</a>').html
      expect(out).toContain('target="_blank"')
      expect(out).toContain('rel="noopener noreferrer"')
    })

    it('覆盖作者写的危险 rel 值', () => {
      // 作者可能写 rel="opener" 反向利用 window.opener
      const out = renderMarkdown('<a href="https://x.com" target="_blank" rel="opener">x</a>').html
      expect(out).toContain('rel="noopener noreferrer"')
      expect(out).not.toContain('rel="opener"')
    })

    it('非 _blank 的 target 不受影响', () => {
      const out = renderMarkdown('<a href="https://x.com">x</a>').html
      expect(out).not.toContain('rel=')
    })
  })

  describe('正常内容保留', () => {
    it('保留段落、标题、列表', () => {
      const out = renderMarkdown('# 标题\n\n段落\n\n- 一\n- 二').html
      expect(out).toContain('<h1')
      expect(out).toContain('<p>')
      expect(out).toContain('<li>')
    })

    it('保留表格', () => {
      const out = renderMarkdown('| a | b |\n| --- | --- |\n| 1 | 2 |').html
      expect(out).toContain('<table>')
      expect(out).toContain('<th>')
    })

    it('保留代码块的语言 class', () => {
      const out = renderMarkdown('```ts\nconst a = 1\n```').html
      expect(out).toContain('language-ts')
    })

    it('保留标题锚点 id', () => {
      const out = renderMarkdown('## 关于我').html
      expect(out).toContain('id="')
    })
  })

  describe('sanitizeHtml 直接调用', () => {
    it('拦掉 data: URI', () => {
      const out = sanitizeHtml('<img src="data:image/svg+xml;base64,AAA">')
      expect(out).not.toContain('data:')
    })
  })
})

describe('代码高亮的净化', () => {
  it('高亮输出经过 DOMPurify —— span/class 结构保留', async () => {
    const out = await highlightCode('const a = 1', 'ts')
    expect(out).not.toBeNull()
    // 高亮的语义标签要活下来，否则高亮就没意义了
    expect(out).toContain('span')
    expect(out).toContain('class=')
  })

  it('高亮输出里的 script 被拦掉', async () => {
    // 代码原文里含 HTML —— 高亮后的文本必须被转义，不能变成真标签
    const out = await highlightCode('<script>alert(1)</script>', 'html')
    expect(out).not.toContain('<script')
  })

  it('未注册语言返回 null（保持原文不着色）', async () => {
    const out = await highlightCode('some code', 'not-a-real-language')
    expect(out).toBeNull()
  })
})
