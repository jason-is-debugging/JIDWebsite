import { describe, expect, it } from 'vitest'
import { findMermaidBlocks, renderMarkdown } from '@/components/markdown/markdownPipeline'

/**
 * Markdown 渲染管线的单元测试
 *
 * 重点覆盖安全过滤 —— 这是全站四处复用的基础组件，
 * 一旦漏掉过滤规则，XSS 会同时影响博客详情、网盘预览、关于页、后台预览
 */
describe('renderMarkdown — 安全过滤', () => {
  it('过滤 script 标签', () => {
    const { html } = renderMarkdown("<script>alert('xss')</script>")
    expect(html).not.toContain('<script')
    expect(html).not.toContain('alert(')
  })

  it('过滤 on* 事件属性', () => {
    const { html } = renderMarkdown('<img src="x" onerror="alert(1)">')
    expect(html).not.toContain('onerror')
  })

  it('过滤 javascript: 协议', () => {
    const { html } = renderMarkdown('<a href="javascript:alert(1)">点我</a>')
    expect(html).not.toContain('javascript:')
  })

  it('过滤 iframe / object / embed', () => {
    const { html } = renderMarkdown('<iframe src="https://evil.com"></iframe>')
    expect(html).not.toContain('<iframe')
  })

  it('保留正常的图片标签', () => {
    const { html } = renderMarkdown('![说明](https://example.com/a.png)')
    expect(html).toContain('<img')
    expect(html).toContain('https://example.com/a.png')
  })

  it('保留正常的 http 链接', () => {
    const { html } = renderMarkdown('<a href="https://example.com">链接</a>')
    expect(html).toContain('href="https://example.com"')
  })

  it('保留站内相对路径链接', () => {
    const { html } = renderMarkdown('<a href="/about">关于</a>')
    expect(html).toContain('href="/about"')
  })
})

describe('renderMarkdown — 标题锚点', () => {
  it('为标题生成 id', () => {
    const { headings } = renderMarkdown('# 第一章\n\n## 第二章')
    expect(headings).toHaveLength(2)
    expect(headings[0].id).toBe('第一章')
    expect(headings[1].id).toBe('第二章')
  })

  it('同名标题自动去重', () => {
    const { headings } = renderMarkdown('# 标题\n\n# 标题\n\n# 标题')
    expect(headings.map((h) => h.id)).toEqual(['标题', '标题-2', '标题-3'])
  })

  it('只收集 level ≤ 4 的标题', () => {
    const { headings } = renderMarkdown('# 一\n\n## 二\n\n### 三\n\n#### 四\n\n##### 五')
    expect(headings).toHaveLength(4)
  })

  it('空内容返回空结果', () => {
    const result = renderMarkdown('')
    expect(result.html).toBe('')
    expect(result.headings).toHaveLength(0)
  })

  it('只有空白字符也返回空结果', () => {
    const result = renderMarkdown('   \n  \t ')
    expect(result.html).toBe('')
  })
})

describe('renderMarkdown — 表格与代码', () => {
  it('表格包一层横向滚动容器', () => {
    const { html } = renderMarkdown('| A | B |\n| --- | --- |\n| 1 | 2 |')
    expect(html).toContain('markdown-table-wrapper')
    expect(html).toContain('<table>')
  })

  it('代码块保持 pre/code 结构', () => {
    const { html } = renderMarkdown('```js\nconst a = 1\n```')
    expect(html).toContain('<pre>')
    expect(html).toContain('language-js')
  })
})

describe('findMermaidBlocks', () => {
  it('识别 mermaid 代码块', () => {
    const { html } = renderMarkdown('```mermaid\ngraph TD\n  A --> B\n```')
    const blocks = findMermaidBlocks(html)
    expect(blocks).toHaveLength(1)
    expect(blocks[0].source).toContain('graph TD')
  })

  it('普通代码块不算 mermaid', () => {
    const { html } = renderMarkdown('```js\nconst a = 1\n```')
    expect(findMermaidBlocks(html)).toHaveLength(0)
  })

  it('多个 mermaid 块按顺序编号', () => {
    const { html } = renderMarkdown('```mermaid\nA\n```\n\n```mermaid\nB\n```')
    const blocks = findMermaidBlocks(html)
    expect(blocks).toHaveLength(2)
    expect(blocks[0].index).toBe(0)
    expect(blocks[1].index).toBe(1)
  })
})
