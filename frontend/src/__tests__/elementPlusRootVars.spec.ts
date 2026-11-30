// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { build } from 'vite'

/**
 * Element Plus 根变量完整性回归（2026-11-30 生产缺陷）
 *
 * ## 曾经的 bug
 *
 * `src/plugins/element-plus.ts` 按需引入了 22 个组件样式，
 * 但**漏了 `element-plus/theme-chalk/base.css`** ——
 * 而 base.css 才是定义 Element Plus **全部 118 个根变量**的地方。
 *
 * 实测生产 CSS 产物里，这些变量**全部缺失**：
 *
 * ```css
 * :root {
 *   --el-color-white: #fff;        ← 生产产物里没有
 *   --el-color-black: #000;        ← 生产产物里没有
 *   --el-component-size: 32px;     ← 生产产物里没有
 *   --el-transition-duration: .3s; ← 生产产物里没有
 * }
 * ```
 *
 * ## 为什么后果这么严重
 *
 * 不是「少几个变量」，而是**整条 color 声明失效**：
 *
 * ```css
 * .el-button--primary { --el-button-text-color: var(--el-color-white); }
 * .el-button           { color: var(--el-button-text-color); }
 * ```
 *
 * `--el-color-white` 未定义 → 引用它的自定义属性整个失效
 * → `color` 声明失效 → 按钮退回浏览器默认 `color: inherit`
 * → 继承到 body 的 `--color-text-primary`（`#303133` 深灰）
 *
 * 结果就是「靛蓝底 + 深灰字」的主色按钮，几乎读不出来。
 *
 * 受影响的不止按钮：所有实心按钮（success/danger/warning/info）、
 * `el-tag` 的 solid 变体、`el-switch`、`el-badge`、`el-avatar`
 * 等凡是引用 `--el-color-white` / `--el-color-black` /
 * `--el-component-size` / `--el-transition-*` / `--el-font-size-*`
 * 的地方都会退化。
 *
 * ## 为什么测「产物」而不是测「源码」
 *
 * 断言源码里有没有 `import 'element-plus/theme-chalk/base.css'`
 * 只能守住**这一种写法**。将来有人改成：
 * - 在 `main.ts` 里 import base.css
 * - 或者从 `element-plus/theme-chalk/index.css` 整包 import
 * - 或者自己手写一份根变量
 *
 * 源码断言会误报，而**产物断言不会** ——
 * 产物里有没有这 118 个变量，才是「按钮到底是不是白字」的决定性因素。
 *
 * ## 产物是**当场构建**的，不是读 dist/
 *
 * ⚠️ 读 `dist/` 会被**陈旧产物**骗过 —— 改了源码但没重新构建，
 *    测试仍然绿，回归就漏过去了。
 *
 * 所以这里用 Vite 的编程式 API **在测试里现构建**一份 CSS，
 * 保证断言的对象永远和当前源码一致。
 */

/** 关键根变量 —— 挑的是「一旦缺失就有肉眼可见症状」的那几个 */
const REQUIRED_ROOT_VARS = [
  '--el-color-white',
  '--el-color-black',
  '--el-component-size',
  '--el-font-size-base',
  '--el-transition-duration',
  '--el-transition-function-ease-in-out-bezier',
  '--el-border-radius-base',
  '--el-border-color',
  '--el-text-color-primary',
  '--el-text-color-regular',
  '--el-fill-color-light',
  '--el-index-popper',
] as const

/** 插件文件路径 */
const PLUGIN_PATH = resolve(process.cwd(), 'src/plugins/element-plus.ts')

/**
 * 当场构建一份 CSS 产物
 *
 * 只构建 CSS（`build.cssCodeSplit` 保持默认，JS 产物不关心），
 * 用 `write: false` 让 Vite 把产物留在内存里 —— 不落盘、不污染 dist/。
 */
async function buildCssBundle(): Promise<string> {
  const result = await build({
    configFile: resolve(process.cwd(), 'vite.config.ts'),
    logLevel: 'error',
    build: {
      write: false,
      minify: false,
      lib: {
        entry: resolve(process.cwd(), 'src/main.ts'),
        formats: ['es'],
        fileName: 'entry',
      },
    },
  })

  // build() 的返回可能是 RollupOutput 或 RollupWatcher ——
  // watch 模式没有 output，但这里没开 watch，理论上不会是它。
  // 用类型守卫收窄，而不是 any。
  const bundle = Array.isArray(result) ? result[0] : result
  if (!('output' in bundle)) {
    throw new Error('Vite build 返回的不是 RollupOutput —— 无法读取产物')
  }

  const cssChunks = bundle.output.filter(
    (o): o is Extract<typeof o, { type: 'asset' }> =>
      o.type === 'asset' && o.fileName.endsWith('.css'),
  )

  if (cssChunks.length === 0) {
    throw new Error('构建产物里没有 CSS chunk')
  }
  // 入口 chunk 的 CSS 是最大的那个（路由级 CSS 都很小）
  const sorted = [...cssChunks].sort((a, b) => textOf(b).length - textOf(a).length)
  return textOf(sorted[0])
}

/**
 * Rollup 的 asset source 可能是 string 或 Uint8Array
 *
 * ⚠️ CSS chunk 实际总是 string，但类型上两者都可能 —— 这里都处理掉，
 *    不用 as 强转，也不引入 any。
 */
function textOf(asset: { source: string | Uint8Array }): string {
  return typeof asset.source === 'string' ? asset.source : new TextDecoder().decode(asset.source)
}

/**
 * 找出**真正生效**的 base.css import 行号
 *
 * ⚠️ **必须排除注释行** ——
 *    直接用正则 `import\s+'element-plus/theme-chalk/base\.css'` 全文匹配会
 *    被注释里的同一串文字命中（负向验证时实测踩过这个坑：
 *    把 import 注释掉，测试仍然绿 —— 因为文件顶部的说明注释里
 *    就写着这串路径）。
 *
 *    只认**行首就是 import** 的行（顶格、无前缀），
 *    这样注释掉 import 一定会被测出来。
 */
function findBaseCssImportLine(source: string): number {
  const lines = source.split('\n')
  for (let i = 0; i < lines.length; i++) {
    // 顶格 import，或 import 前只有空白
    if (/^\s*import\s+'element-plus\/theme-chalk\/base\.css'\s*;?\s*$/.test(lines[i])) {
      return i
    }
  }
  return -1
}

describe('Element Plus 根变量 —— 源码层', () => {
  it('plugins/element-plus.ts 引入了 base.css（且不是被注释掉的）', () => {
    const source = readFileSync(PLUGIN_PATH, 'utf-8')
    expect(
      findBaseCssImportLine(source),
      'src/plugins/element-plus.ts 必须有一行生效的 import "element-plus/theme-chalk/base.css"。\n' +
        'base.css 定义了 Element Plus 全部 118 个根变量' +
        '（--el-color-white / --el-color-black / --el-component-size / --el-transition-* 等）。\n' +
        '漏掉它 → 实心按钮的文字色声明整个失效 → 退回继承 body 的深灰 #303133，\n' +
        '表现为「靛蓝底 + 深灰字」，几乎读不出来（已在生产环境复现）。\n' +
        '⚠️ 把 import 注释掉**不算数** —— 那样根变量同样缺失，症状一模一样。',
    ).toBeGreaterThan(-1)
  })

  it('base.css 的 import 在各组件样式之前 —— 主题覆盖要能赢', () => {
    const source = readFileSync(PLUGIN_PATH, 'utf-8')
    const baseIdx = findBaseCssImportLine(source)
    const firstComponentIdx = source.indexOf("import 'element-plus/theme-chalk/el-")

    expect(baseIdx, '没找到生效的 base.css 的 import').toBeGreaterThan(-1)
    expect(firstComponentIdx, '没找到组件样式的 import').toBeGreaterThan(-1)
    expect(
      baseIdx,
      'base.css 应在组件样式之前 import —— base.css 只含 :root 变量，' +
        '放在后面会让组件样式里的默认值反而覆盖主题变量。',
    ).toBeLessThan(firstComponentIdx)
  })
})

describe('Element Plus 根变量 —— 构建产物层', () => {
  /**
   * 只构建一次，供下面三条断言共用
   *
   * ⚠️ 每次断言各构建一次会让测试跑 20 秒以上 —— Vite 构建不便宜。
   */
  const cssPromise = buildCssBundle()

  it('产物里 12 个关键根变量齐全', async () => {
    const css = await cssPromise

    const missing = REQUIRED_ROOT_VARS.filter((v) => !css.includes(`${v}:`))
    expect(
      missing,
      `构建产物里缺少这些根变量：\n${missing.join('\n')}\n\n` +
        '多半是 src/plugins/element-plus.ts 里的 base.css import 被删了。\n' +
        '这会让实心按钮的文字色退化成深灰（生产环境已复现）。',
    ).toEqual([])
  }, 60_000)

  it('--el-color-white 的最终值是白色（不是空 / 不是深灰）', async () => {
    const css = await cssPromise

    // 取**最后一次**声明 —— CSS 级联后声明者胜
    const matches = [...css.matchAll(/--el-color-white:\s*([^;}]+)/g)]
    expect(matches.length, '产物里找不到 --el-color-white 的声明').toBeGreaterThan(0)

    const finalValue = matches[matches.length - 1][1].trim().toLowerCase()
    expect(
      finalValue,
      '--el-color-white 应该是 #fff —— 它是实心按钮文字色的唯一来源。\n' +
        '缺失时 .el-button 的 color 声明整个失效，按钮退回继承 body 的深灰 #303133。',
    ).toBe('#fff')
  }, 60_000)

  it('主题令牌覆盖了 Element 默认主色 —— 最终值不是 Element 蓝', async () => {
    const css = await cssPromise

    // ⚠️ 产物里 `--el-color-primary` 会出现**两次**：
    //    base.css 的默认值 #409eff（先）和 element-theme.css 的覆盖值（后）。
    //    CSS 级联是「后声明者胜」，所以要断言**最后一次**声明的值 ——
    //    这才是浏览器最终采用的值。
    const matches = [...css.matchAll(/--el-color-primary:\s*([^;}]+)/g)]
    expect(matches.length, '产物里找不到 --el-color-primary 的声明').toBeGreaterThan(0)

    const finalValue = matches[matches.length - 1][1].trim()
    expect(
      finalValue,
      '最终生效的 --el-color-primary 应该是 var(--color-primary)（项目靛蓝令牌），\n' +
        '不是 Element 默认的 #409eff —— 否则会出现「Element 蓝」和「项目靛蓝」两套主色。',
    ).toBe('var(--color-primary)')
  }, 60_000)
})
