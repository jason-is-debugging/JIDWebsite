/**
 * 高亮功能端到端验证
 *
 * 验证「按语言注册」的高亮器真的能：
 * 1. 给已知语言着色
 * 2. 未知语言安全跳过（不抛异常）
 * 3. 无语言标识跳过
 * 4. XSS 过滤仍有效（highlight 的输出要过 dompurify）
 *
 * 跑法：node scripts/verify-highlight.mjs
 */

import { JSDOM } from 'jsdom'

const dom = new JSDOM('<!doctype html><html><body></body></html>')
globalThis.window = dom.window
globalThis.document = dom.window.document

const core = (await import('highlight.js/lib/core')).default
const rust = (await import('highlight.js/lib/languages/rust')).default
const javascript = (await import('highlight.js/lib/languages/javascript')).default
core.registerLanguage('rust', rust)
core.registerLanguage('javascript', javascript)

let failed = 0
function check(name, condition, detail = '') {
  const mark = condition ? '✓' : '✗'
  console.log(`${mark} ${name}${detail ? ' — ' + detail : ''}`)
  if (!condition) failed++
}

console.log('=== 高亮功能验证 ===\n')

// 1. 已知语言着色
const rustOut = core.highlight('fn main() { let x = 1; }', { language: 'rust' }).value
check('rust 着色生效', rustOut.includes('hljs-keyword'), rustOut.slice(0, 60))

const jsOut = core.highlight('const a = 1;', { language: 'javascript' }).value
check('javascript 着色生效', jsOut.includes('hljs-keyword'))

// 2. 未注册语言 —— getLanguage 返回 undefined，不应抛异常
check(
  '未注册语言 getLanguage 返回 undefined',
  core.getLanguage('brainfuck') === undefined,
)

let threw = false
try {
  core.highlight('+++.', { language: 'brainfuck' })
} catch {
  threw = true
}
check('未注册语言 highlight 抛异常（说明必须先 getLanguage 检查）', threw)

// 3. 无语言标识 —— 我们的实现先 getLanguage 再 highlight，直接跳过
const plainLang = 'plaintext'
const skipped = core.getLanguage(plainLang) ? core.highlight('plain text', { language: plainLang }).value : null
check('无语言标识安全跳过（返回 null）', skipped === null)

// 4. XSS 过滤
const DOMPurify = (await import('dompurify')).default
const evil = '<script>alert(1)</script><img src=x onerror=alert(2)>'
const highlighted = core.highlight(evil, { language: 'rust' }).value
const cleaned = DOMPurify.sanitize(highlighted)
check('script 标签被过滤', !cleaned.includes('<script'))
// `onerror` 可能以转义文本形式出现（&lt;img src=x onerror=…&gt;），那是纯文本不是属性。
// 真正的判定标准是**没有可执行的 img 标签**，以及不含未转义的属性语法。
check('img 标签被过滤（不含 <img）', !cleaned.includes('<img'))
check('script 闭合标签被过滤', !cleaned.includes('</script>'))
check(
  '没有未转义的事件属性（on*= 不紧跟 < 标签）',
  !/<[^>]*\son[a-z]+\s*=/i.test(cleaned),
)
// 结果里只应剩下 span 与转义文本
const tags = [...cleaned.matchAll(/<([a-zA-Z][\w-]*)/g)].map((m) => m[1].toLowerCase())
const unexpected = tags.filter((t) => t !== 'span')
check('只剩 span 标签（无其它可执行元素）', unexpected.length === 0, unexpected.join(','))

// 5. 实际渲染到 DOM
const pre = document.createElement('pre')
const code = document.createElement('code')
code.className = 'language-rust'
code.textContent = 'fn main() {}'
pre.appendChild(code)
document.body.appendChild(pre)

const lang = Array.from(code.classList)
  .find((cls) => cls.startsWith('language-'))
  ?.replace('language-', '')
const out = core.getLanguage(lang) ? core.highlight(code.textContent ?? '', { language: lang }).value : null
if (out !== null) code.innerHTML = out
check('DOM 渲染后有 hljs span', code.innerHTML.includes('hljs-'), code.innerHTML.slice(0, 60))

console.log(`\n${failed === 0 ? '全部通过' : failed + ' 项失败'}`)
process.exit(failed === 0 ? 0 : 1)
