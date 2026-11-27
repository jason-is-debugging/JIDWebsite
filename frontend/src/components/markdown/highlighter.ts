/**
 * 代码高亮器 —— 按语言注册，不整包引入
 *
 * ## 为什么不用整包
 *
 * `import('highlight.js')` 会把**全部语言**的定义打进 bundle。
 * 更糟的是 `highlightAuto()` —— 自动识别需要所有语言的定义参与匹配，
 * 首次调用实测 **+26.6 MB JS heap、191 ms**（低配部署可行性报告 §2.5）。
 * 0.5G 内存的机器上，访客打开一个含代码块的文章就可能吃掉这么多内存。
 *
 * ## 现在的做法
 *
 * - 只注册本站用得到的语言（个人技术博客的常见语言）
 * - 语言由 markdown 的 fence info 决定（```rust）
 * - **没有语言标识的代码块不着色** —— 不猜
 * - **未注册的语言不着色** —— 不 fallback 到自动识别
 *
 * 未着色只是没有颜色，不影响可读性；反过来则要付出整包内存的代价。
 */

import type { HLJSApi } from 'highlight.js'
import { sanitizeHtml } from './markdownPipeline'

/**
 * 需要注册的语言
 *
 * 覆盖个人技术博客的常见场景：后端 / 前端 / 脚本 / 数据 / 标记语言。
 * 加语言是有成本的（每个语言定义约 3–20 KB），不用就不注册。
 */
const LANGUAGE_MODULES = {
  rust: () => import('highlight.js/lib/languages/rust'),
  typescript: () => import('highlight.js/lib/languages/typescript'),
  javascript: () => import('highlight.js/lib/languages/javascript'),
  python: () => import('highlight.js/lib/languages/python'),
  bash: () => import('highlight.js/lib/languages/bash'),
  json: () => import('highlight.js/lib/languages/json'),
  sql: () => import('highlight.js/lib/languages/sql'),
  go: () => import('highlight.js/lib/languages/go'),
  java: () => import('highlight.js/lib/languages/java'),
  c: () => import('highlight.js/lib/languages/c'),
  cpp: () => import('highlight.js/lib/languages/cpp'),
  yaml: () => import('highlight.js/lib/languages/yaml'),
  xml: () => import('highlight.js/lib/languages/xml'),
  markdown: () => import('highlight.js/lib/languages/markdown'),
  ini: () => import('highlight.js/lib/languages/ini'),
  diff: () => import('highlight.js/lib/languages/diff'),
  css: () => import('highlight.js/lib/languages/css'),
  scss: () => import('highlight.js/lib/languages/scss'),
} as const

/** 已注册的语言名 */
export type RegisteredLanguage = keyof typeof LANGUAGE_MODULES

/** 所有已注册的语言名 —— 供测试用 */
export const REGISTERED_LANGUAGES = Object.keys(LANGUAGE_MODULES) as RegisteredLanguage[]

/**
 * 语言名归一
 *
 * markdown 的 fence info 可能带额外信息（```rust ignore、```rust title="x"），
 * 取第一段即可；常见别名映射到正式名。
 */
const ALIASES: Record<string, RegisteredLanguage> = {
  js: 'javascript',
  ts: 'typescript',
  py: 'python',
  sh: 'bash',
  zsh: 'bash',
  yml: 'yaml',
  md: 'markdown',
  'c++': 'cpp',
  rs: 'rust',
  golang: 'go',
  htm: 'xml',
  html: 'xml',
  text: 'ini',
  conf: 'ini',
}

/** 把 fence info 归一成注册过的语言名；没有或没注册则返回 null */
export function resolveLanguage(fenceInfo: string | null | undefined): RegisteredLanguage | null {
  if (!fenceInfo) return null
  // fence info 可能是 "rust ignore" 或 "rust{1,3}"，取第一段
  const raw = fenceInfo.trim().split(/[\s{,:]/)[0]?.toLowerCase()
  if (!raw) return null
  const alias = ALIASES[raw]
  if (alias) return alias
  if (raw in LANGUAGE_MODULES) return raw as RegisteredLanguage
  return null
}

/** 高亮器实例 */
let hljsInstance: HLJSApi | null = null
/** 注册完成的 promise 缓存，避免并发时重复注册 */
let registerPromise: Promise<HLJSApi> | null = null

/**
 * 加载并注册语言
 *
 * 动态 import 让 highlight.js 与各语言定义都进独立 chunk，
 * 没有代码块的页面根本不会下载。
 */
export function loadHighlighter(): Promise<HLJSApi> {
  if (hljsInstance) return Promise.resolve(hljsInstance)
  if (registerPromise) return registerPromise

  registerPromise = (async () => {
    const names = Object.keys(LANGUAGE_MODULES) as RegisteredLanguage[]
    const [core, ...modules] = await Promise.all([
      import('highlight.js/lib/core'),
      ...names.map((name) => LANGUAGE_MODULES[name]()),
    ])

    const instance = core.default
    names.forEach((name, i) => {
      const mod = modules[i] as { default: unknown }
      instance.registerLanguage(name, mod.default as never)
    })

    hljsInstance = instance
    return instance
  })()

  return registerPromise
}

/**
 * 高亮一段代码
 *
 * @param code 代码原文
 * @param language fence info 里的语言标识
 * @returns 高亮后的 HTML；**无法着色时返回 null**（调用方应保持原文）
 *
 * ⚠️ 返回的 HTML 已经过 DOMPurify 净化。
 *
 * 净化放在函数内部而不是调用方，原因是代码高亮的输出会经由
 * `code.innerHTML = ...` 二次写进 DOM —— 这条路径不经过 renderMarkdown，
 * 如果净化只在管线里做，这一步就会绕过安全边界。
 * 收在函数内部，任何调用方都拿不到未净化的 HTML。
 */
export async function highlightCode(
  code: string,
  language: string | null | undefined,
): Promise<string | null> {
  const name = resolveLanguage(language)
  // 没有语言标识，或语言未注册 → 不着色，不 fallback
  if (!name) return null

  try {
    const hljs = await loadHighlighter()
    // getLanguage 确认注册过，避免 highlight() 抛异常
    if (!hljs.getLanguage(name)) return null
    return sanitizeHtml(hljs.highlight(code, { language: name }).value)
  } catch {
    // 高亮失败不影响代码显示
    return null
  }
}
