import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

/**
 * 网盘后台 · 移动端响应式适配（审计 G1 / G3）
 *
 * ## 为什么测 CSS 而不是不测
 *
 * G1（吸底 Tab）与 G3（底部吸底操作条）是**纯样式改动** ——
 * jsdom 不做布局计算，测不了「元素在不在底部」，但**能测规则本身**：
 *
 * - 移动端规则是否在 `@media (max-width: 767px)` 里（桌面端不受影响的前提）
 * - 吸底声明是否齐全（`position: sticky` + `bottom: 0`）
 * - Tab 高度是不是设计要求的 48px
 * - 操作条是不是 `flex-wrap: wrap` + 按钮 `flex: 1`
 *
 * 这些都是**能在回归时被打破的断言** —— 删掉 `position: sticky` 测试就红。
 * 真正「元素在哪」的部分（实际像素位置）留给浏览器验证，
 * 本文件不假装能测。
 *
 * ⚠️ 这里**不引入 postcss 等解析库** —— 项目约定「不引入重复功能的依赖」。
 *    规则提取用正则就够了：样式表是本项目自己写的，格式可控。
 */

/**
 * 样式表绝对路径
 *
 * ⚠️ vitest 跑在类浏览器环境里，`import.meta.url` 是 http 协议，
 *    `fileURLToPath` 会抛「The URL must be of scheme file」。
 *    所以用 `process.cwd()`（= frontend/）拼绝对路径。
 */
const CSS_PATH = resolve(process.cwd(), 'src/views/admin/driveAdminView.css')

/** 样式表全文（已去掉注释 —— 注释会被当成选择器的一部分） */
const css = readFileSync(CSS_PATH, 'utf-8')

/**
 * 去掉 CSS 注释
 *
 * ⚠️ 必须先去掉 —— 否则 `/* 注释 *\/ .foo { ... }` 里的注释会被当成选择器的一部分，
 *    精确匹配就永远匹配不上。
 */
function stripComments(text: string): string {
  return text.replace(/\/\*[\s\S]*?\*\//g, '')
}

/** 移动端断点 —— 与 useMediaQuery / useDialogWidth 共用同一个 */
const MOBILE_QUERY = 'max-width: 767px'

/**
 * 取出某个媒体查询块里的全部规则文本
 *
 * @param query 媒体查询条件（子串匹配）
 */
function mediaBlock(query: string): string {
  const source = stripComments(css)
  const out: string[] = []
  const re = /@media[^{]*\{/g
  let m: RegExpExecArray | null
  while ((m = re.exec(source)) !== null) {
    if (!m[0].includes(query)) continue
    // 从 '{' 开始做花括号配平，取出块内文本
    let depth = 1
    let i = m.index + m[0].length
    for (; i < source.length && depth > 0; i++) {
      if (source[i] === '{') depth++
      else if (source[i] === '}') depth--
    }
    out.push(source.slice(m.index + m[0].length, i - 1))
  }
  return out.join('\n')
}

/**
 * 取出某条选择器的声明块（在给定文本里）
 *
 * @param text 待搜索的 CSS 文本
 * @param selector 选择器
 */
function declarationsOf(text: string, selector: string): string {
  for (const block of stripComments(text).split('}')) {
    const braceIdx = block.indexOf('{')
    if (braceIdx === -1) continue
    const sel = block.slice(0, braceIdx).trim()
    if (sel === selector) return block.slice(braceIdx + 1)
  }
  return ''
}

describe('移动端样式 —— 桌面端不受影响', () => {
  it('所有移动端改动都在 @media (max-width: 767px) 里', () => {
    // 吸底 Tab 的 order / sticky 只应出现在移动端块里
    const mobile = mediaBlock(MOBILE_QUERY)
    expect(mobile).toContain('order: 99')
    expect(mobile).toContain('position: sticky')

    // 桌面端基础样式（媒体查询之外）不应出现 order / sticky
    const outside = stripComments(css).split('@media')[0]
    expect(outside).not.toContain('order: 99')
    expect(outside).not.toContain('position: sticky')
  })

  it('桌面端的 Tab 高度仍是 44px（未被移动端规则污染）', () => {
    const base = declarationsOf(stripComments(css).split('@media')[0], '.drive-admin-view__tabs')
    expect(base).toContain('height: 44px')
  })
})

describe('G1 · 移动端底部吸底 Tab', () => {
  const mobile = mediaBlock(MOBILE_QUERY)

  it('Tab 是 sticky 吸底', () => {
    const decl = declarationsOf(mobile, '.drive-admin-view__tabs')
    expect(decl).toContain('position: sticky')
    expect(decl).toContain('bottom: 0')
  })

  it('Tab 用 flex order 挪到末尾 —— DOM 顺序不变但视觉在底部', () => {
    const decl = declarationsOf(mobile, '.drive-admin-view__tabs')
    expect(decl).toContain('order: 99')
  })

  it('Tab 高度是设计要求的 48px', () => {
    const decl = declarationsOf(mobile, '.drive-admin-view__tabs')
    expect(decl).toContain('height: var(--drive-admin-tabs-height)')

    // 变量本身定义在 .drive-admin-view 上，值必须是 48px
    const viewDecl = declarationsOf(stripComments(css).split('@media')[0], '.drive-admin-view')
    expect(viewDecl).toContain('--drive-admin-tabs-height: 48px')
  })

  it('吸底后分隔线在顶部而不是底部', () => {
    const decl = declarationsOf(mobile, '.drive-admin-view__tabs')
    expect(decl).toContain('border-top: 1px solid var(--color-border-lighter)')
    expect(decl).toContain('border-bottom: none')
  })

  it('列表底部留了余量，最后一行不会被吸底 Tab 盖住', () => {
    const decl = declarationsOf(mobile, '.drive-admin-view__content')
    expect(decl).toContain('padding-bottom: var(--drive-admin-tabs-height)')
  })
})

describe('G3 · 移动端底部吸底操作条', () => {
  const mobile = mediaBlock(MOBILE_QUERY)

  it('操作条是 sticky 吸底', () => {
    const decl = declarationsOf(mobile, '.drive-admin-view__actions')
    expect(decl).toContain('position: sticky')
    expect(decl).toContain('bottom: 0')
  })

  it('操作条用 flex order 挪到内容区末尾', () => {
    const decl = declarationsOf(mobile, '.drive-admin-view__actions')
    expect(decl).toContain('order: 99')
  })

  it('按钮可换行（375px 下三个文字按钮 + 提示横排放不下）', () => {
    const decl = declarationsOf(mobile, '.drive-admin-view__actions')
    expect(decl).toContain('flex-wrap: wrap')
  })

  it('按钮通栏 —— flex: 1 均分一行', () => {
    const decl = declarationsOf(
      mobile,
      '.drive-admin-view__actions > *:not(.drive-admin-view__selected)',
    )
    expect(decl).toContain('flex: 1 1 0%')
  })

  it('「已选 N 项」提示独占一行', () => {
    const decl = declarationsOf(mobile, '.drive-admin-view__selected')
    expect(decl).toContain('flex: 0 0 100%')
  })

  it('吸底后分隔线在顶部而不是底部', () => {
    const decl = declarationsOf(mobile, '.drive-admin-view__actions')
    expect(decl).toContain('border-top: 1px solid var(--color-border-lighter)')
    expect(decl).toContain('border-bottom: none')
  })
})
