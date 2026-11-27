/** Markdown 渲染选项 —— 全站统一，四个复用点共用同一套默认值 */
export interface MarkdownRenderOptions {
  /** 是否注入标题锚点 id */
  anchorHeadings: boolean
  /** 是否启用 Mermaid 懒加载 */
  enableMermaid: boolean
  /** 是否启用代码高亮 + 复制按钮 */
  enableHighlight: boolean
}

/** Markdown 编辑器的布局模式 */
export type MarkdownEditorLayout = 'write' | 'preview' | 'split'

/** 全站默认渲染选项 */
export const DEFAULT_MARKDOWN_OPTIONS: MarkdownRenderOptions = {
  anchorHeadings: true,
  enableMermaid: true,
  enableHighlight: true,
}

/** 渲染管线输出的结果 */
export interface RenderedMarkdown {
  html: string
  /** 注入的标题锚点列表，阶段三侧边目录用 */
  headings: HeadingAnchor[]
}

/** 标题锚点 */
export interface HeadingAnchor {
  /** 稳定 id，同名标题自动去重后缀 */
  id: string
  text: string
  /** 层级 1-4，超出 4 级不进目录 */
  level: number
}
