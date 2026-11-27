import MarkdownIt from 'markdown-it'
import DOMPurify from 'dompurify'
import type { HeadingAnchor, MarkdownRenderOptions, RenderedMarkdown } from '@/types/markdown'
import { DEFAULT_MARKDOWN_OPTIONS } from '@/types/markdown'

/**
 * 全站统一的 Markdown 渲染管线（纯函数，无 Vue 依赖）
 *
 * 管线顺序：
 *   Markdown 源文
 *     → markdown-it 解析（html: true，原始 HTML 交给后续过滤处理）
 *     → 收集标题（level ≤ 4）并生成稳定锚点 id
 *     → 生成 HTML
 *     → DOMPurify 安全过滤
 *     → 返回 { html, headings }
 *
 * 安全过滤必须在这一层做，不能散到组件里：
 * 否则某个调用方绕过管线直接塞 HTML 就会漏掉过滤
 */

/**
 * DOMPurify 允许的标签 —— 依据需求文档 §五.4
 *
 * 导出给 highlighter 复用：代码高亮的输出（`<span class="hljs-xxx">`）
 * 也要过同一套净化，调用方拿不到未净化的 HTML
 */
export const ALLOWED_TAGS = [
  'p', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6',
  'ul', 'ol', 'li',
  'blockquote', 'pre', 'code',
  'table', 'thead', 'tbody', 'tfoot', 'tr', 'th', 'td', 'caption',
  'a', 'img', 'video', 'audio', 'source',
  'hr', 'strong', 'em', 'del', 's', 'br', 'span', 'div',
  'figure', 'figcaption', 'details', 'summary',
]

/** DOMPurify 允许的属性 */
export const ALLOWED_ATTR = [
  'href', 'title', 'target', 'rel',
  'src', 'alt', 'width', 'height', 'loading',
  'controls', 'poster', 'preload',
  'class', 'id', 'start', 'type', 'colspan', 'rowspan',
]

/**
 * 允许的 URL 协议
 *
 * 白名单形式：http / https / mailto 与站内相对路径、锚点。
 *
 * 末尾的 `[^:\s]*$` 是为 `target="_blank"` 这类**非 URI 属性**留的 ——
 * DOMPurify 会拿这个正则去试所有属性的值，`_blank` 不含冒号也不含空白，
 * 匹配这一支才能保住 target 属性不被误剥。
 *
 * ⚠️ 这个正则**拦不住 data:**。DOMPurify 对 img / video / audio / source
 * 有 DATA_URI_TAGS 的特殊放行逻辑，正则对它们不生效。
 * 危险协议靠 belowHook 的 uponSanitizeAttribute 显式黑名单兜底。
 */
export const ALLOWED_URI_REGEXP = /^(?:https?:|mailto:|#|\/(?!\/)|[^:\s]*$)/i

/** 危险协议黑名单 —— 显式列出，不依赖 URI 正则 */
const DANGEROUS_PROTOCOLS = /^(?:javascript|data|vbscript|file|blob):/i

/** 禁止的标签 —— script / iframe 等可执行或可嵌套文档的容器 */
export const FORBID_TAGS = [
  'script', 'iframe', 'object', 'embed', 'form', 'input', 'style', 'link', 'base',
]

/**
 * 全站统一的净化配置
 *
 * 导出给 highlighter 复用 —— 代码高亮的输出必须过同一套规则，
 * 否则 <pre><code> 这条二次写入 DOM 的路径会绕过管线。
 */
export const SANITIZE_CONFIG = {
  ALLOWED_TAGS,
  ALLOWED_ATTR,
  ALLOWED_URI_REGEXP,
  FORBID_TAGS,
}

/**
 * 全站唯一的 DOMPurify 入口
 *
 * 任何写进 DOM 的 HTML 都要走这里 —— 包括代码高亮的输出
 * （高亮结果经 `code.innerHTML = ...` 二次写入，不经过 renderMarkdown，
 *  净化只在管线里做的话这一步会绕过安全边界）。
 *
 * hook 用 addHook / removeHook 成对注册，而不是 sanitize 的第三个参数：
 * 实测第三个参数的 hooks **完全不会被调用**（DOMPurify 内部按
 * `hooks.uponSanitizeAttribute` 的存在与否走不同的代码路径），
 * 只有 addHook 注册的全局 hook 才生效。成对移除保证不污染后续调用。
 */
export function sanitizeHtml(html: string): string {
  DOMPurify.addHook('uponSanitizeAttribute', (_node, data) => {
    if (!data.attrValue) return
    // 危险协议走显式黑名单 —— 不能只靠 ALLOWED_URI_REGEXP，
    // 它对 img / video 等 DATA_URI_TAGS 根本不生效
    if (DANGEROUS_PROTOCOLS.test(data.attrValue.trim())) {
      data.keepAttr = false
    }
  })

  DOMPurify.addHook('afterSanitizeAttributes', (node) => {
    if (node.tagName !== 'A') return
    if (node.getAttribute('target') !== '_blank') return
    // target="_blank" 必须配 rel，否则新页面能用 window.opener 反向控制本页。
    // 强制覆盖作者写的值 —— 作者可能写 rel="opener" 反向操作。
    node.setAttribute('rel', 'noopener noreferrer')
  })

  try {
    return DOMPurify.sanitize(html, SANITIZE_CONFIG)
  } finally {
    DOMPurify.removeAllHooks()
  }
}

/** 生成 slug：文本转小写，非字母数字换 -，去首尾 - */
function slugify(text: string): string {
  return text
    .trim()
    .toLowerCase()
    .replace(/[^\p{Letter}\p{Number}]+/gu, '-')
    .replace(/^-+|-+$/g, '')
}

/**
 * 生成稳定且唯一的 id
 * 同名标题按出现顺序追加 -2 / -3 后缀
 */
class SlugCounter {
  private readonly counts = new Map<string, number>()

  next(text: string, fallbackIndex: number): string {
    const base = slugify(text) || `section-${fallbackIndex}`
    const seen = this.counts.get(base) ?? 0
    this.counts.set(base, seen + 1)
    return seen === 0 ? base : `${base}-${seen + 1}`
  }
}

/** 采集到的标题信息 */
interface CollectedHeading {
  level: number
  text: string
  id: string
}

/**
 * 渲染 Markdown 源码为安全的 HTML
 * @param source Markdown 源文
 * @param options 渲染选项覆盖，未传的项用全站默认值
 */
export function renderMarkdown(
  source: string,
  options: Partial<MarkdownRenderOptions> = {},
): RenderedMarkdown {
  const opts: MarkdownRenderOptions = { ...DEFAULT_MARKDOWN_OPTIONS, ...options }

  if (!source || !source.trim()) {
    return { html: '', headings: [] }
  }

  const counter = new SlugCounter()
  const collected: CollectedHeading[] = []

  // 用临时实例收集标题，避免污染模块级共享实例
  const instance = new MarkdownIt({
    html: true,
    linkify: true,
    breaks: false,
    typographer: false,
  })

  const defaultHeadingOpen = instance.renderer.rules.heading_open
  instance.renderer.rules.heading_open = (tokens, idx, renderOptions, env, self) => {
    const token = tokens[idx]
    const level = Number(token.tag.slice(1))
    if (level <= 4 && opts.anchorHeadings) {
      // 标题文本取下一个 inline token 的 content
      const inline = tokens[idx + 1]
      const text = inline?.type === 'inline' ? inline.content : ''
      const id = counter.next(text, collected.length + 1)
      collected.push({ level, text: text.trim(), id })
      token.attrSet('id', id)
    }
    const rendered = defaultHeadingOpen
      ? defaultHeadingOpen(tokens, idx, renderOptions, env, self)
      : self.renderToken(tokens, idx, renderOptions)
    return rendered
  }

  const rawHtml = instance.render(source)

  // DOMPurify 清洗：安全过滤在这一步
  const cleanHtml = sanitizeHtml(rawHtml)

  // 表格包一层容器，窄屏时容器横向滚动而不是撑破布局
  const wrappedHtml = wrapTables(cleanHtml)

  const headings: HeadingAnchor[] = collected.map((h) => ({
    id: h.id,
    text: h.text,
    level: h.level,
  }))

  return { html: wrappedHtml, headings }
}

/**
 * 给 <table> 包一层可横向滚动的容器
 * markdown-it 不生成 tbody 之外的结构，直接用正则替换即可
 */
function wrapTables(html: string): string {
  return html.replace(
    /<table>([\s\S]*?)<\/table>/g,
    '<div class="markdown-table-wrapper"><table>$1</table></div>',
  )
}

/** mermaid 代码块 */
export interface MermaidBlock {
  /** 在渲染结果中的顺序号 */
  index: number
  source: string
}

/**
 * 扫描已渲染的 HTML，找出 mermaid 代码块
 * markdown-it 把 ```mermaid 输出成 <pre><code class="language-mermaid">
 */
export function findMermaidBlocks(html: string): MermaidBlock[] {
  const blocks: MermaidBlock[] = []
  const pattern = /<pre><code class="language-mermaid">([\s\S]*?)<\/code><\/pre>/g
  let match = pattern.exec(html)
  while (match !== null) {
    blocks.push({ index: blocks.length, source: decodeHtmlEntities(match[1]) })
    match = pattern.exec(html)
  }
  return blocks
}

/**
 * 去掉 mermaid 块，替换成占位容器
 *
 * 占位容器带 `data-mermaid-index`，组件层渲染完把 SVG 塞进去 ——
 * 图表出现在代码块的**原位**，不会出现「原始代码块 + 图表」同时显示的情况
 */
export function stripMermaidBlocks(html: string): { html: string; blocks: MermaidBlock[] } {
  const blocks: MermaidBlock[] = []
  const stripped = html.replace(
    /<pre><code class="language-mermaid">([\s\S]*?)<\/code><\/pre>/g,
    (_full, code: string) => {
      blocks.push({ index: blocks.length, source: decodeHtmlEntities(code) })
      return `<div class="mermaid-slot" data-mermaid-index="${blocks.length - 1}"></div>`
    },
  )
  return { html: stripped, blocks }
}

/** 解码 HTML 实体，还原代码块原文 */
function decodeHtmlEntities(text: string): string {
  return text
    .replace(/&lt;/g, '<')
    .replace(/&gt;/g, '>')
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&amp;/g, '&')
}
