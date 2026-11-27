/**
 * 高亮器内存对比测试
 *
 * 目的：验证「按语言注册」相比「整包 + highlightAuto」省了多少 JS heap。
 *
 * 跑法：node scripts/measure-highlight-memory.mjs
 *
 * 做法：分别在独立子进程里跑两种策略，测 process.memoryUsage().heapUsed。
 * 独立进程是关键 —— 同一进程里测两次，第一份的分配会影响第二次。
 */

import { spawn } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import { dirname, join } from 'node:path'

const here = dirname(fileURLToPath(import.meta.url))
const root = join(here, '..')

const SAMPLE = `\`\`\`rust
fn main() {
    let x: i32 = 42;
    println!("hello {}", x);
}
\`\`\`

\`\`\`python
def fib(n):
    return n if n < 2 else fib(n-1) + fib(n-2)
\`\`\`
`

/** 在独立进程里跑一段脚本，返回它打印的 heapUsed */
function measure(script) {
  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, ['--expose-gc', '-e', script], {
      cwd: root,
      stdio: ['ignore', 'pipe', 'pipe'],
    })
    let out = ''
    let err = ''
    child.stdout.on('data', (d) => (out += d))
    child.stderr.on('data', (d) => (err += d))
    child.on('close', (code) => {
      if (code !== 0) return reject(new Error(err || `exit ${code}`))
      const last = out.trim().split('\n').pop()
      resolve(Number(last))
    })
  })
}

const gc = 'global.gc();'

// 策略 A：旧做法 —— 整包 + highlightAuto
const scriptOld = `
${gc}
const hljs = (await import('highlight.js')).default;
const before = process.memoryUsage().heapUsed;
const out = hljs.highlightAuto('fn main() { let x: i32 = 42; }').value;
${gc}
console.log(process.memoryUsage().heapUsed - before);
`

// 策略 B：新做法 —— core + 按需注册 + 指定语言
const scriptNew = `
${gc}
const core = (await import('highlight.js/lib/core')).default;
const rust = (await import('highlight.js/lib/languages/rust')).default;
core.registerLanguage('rust', rust);
const before = process.memoryUsage().heapUsed;
const out = core.highlight('fn main() { let x: i32 = 42; }', { language: 'rust' }).value;
${gc}
console.log(process.memoryUsage().heapUsed - before);
`

const kb = (n) => (n / 1024).toFixed(1)

console.log('=== 高亮器内存占用（JS heap 增量）===\n')

const oldHeap = await measure(scriptOld)
console.log(`整包 + highlightAuto : ${kb(oldHeap)} KB`)

const newHeap = await measure(scriptNew)
console.log(`core + 按语言注册     : ${kb(newHeap)} KB`)

console.log(`\n节省 ${kb(oldHeap - newHeap)} KB (${(((oldHeap - newHeap) / oldHeap) * 100).toFixed(1)}%)`)
