import { describe, expect, it } from 'vitest'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

/**
 * 状态标签对比度回归（阶段二状态色裁决）
 *
 * ## 为什么需要这个测试
 *
 * 裁决前的现状是**所有浅底浅字的状态标签都不达标**：
 *
 * | 状态 | 改前 | 对比度 | 改后 | 对比度 |
 * | --- | --- | --- | --- | --- |
 * | 公开 | `#529b2e` on `#f0f9eb` | 3.20 ❌ | `#3f7a28` | 4.83 ✅ |
 * | 私有 | `#b88230` on `#fdf6ec` | 3.12 ❌ | `#8a5a12` | 5.51 ✅ |
 * | 继承 | `#73767a` on `#f4f4f5` | 4.15 ❌ | `#2861aa` on `#eaf2fd` | 5.51 ✅ |
 * | 阻断 | `#7c4dff` on `#f2eeff` | 4.23 ❌ | `#6534d6` | 6.12 ✅ |
 * | 草稿 | `#909399` on `#f4f4f5` | 2.80 ❌ | `#606266` | 5.56 ✅ |
 *
 * 这类问题的本质是「**色值改了，对比度没人守**」——
 * 下一个改色的人很可能直接填一个「看起来协调」的值，悄悄退回 3:1。
 *
 * ## 为什么测 token 而不是测组件
 *
 * 组件级断言需要把底色 / 文字色从 CSS 里抽成 JS 常量，
 * 那是**为了测试而改组件结构** —— 违反项目「小而精、不过度抽象」的约定。
 * 判据是「这个抽象是否让代码更好懂」，答案是「不」。
 *
 * 所以本测试直接读 `tokens.css`：
 * 1. **断言 token 字面值** —— 防止有人把 `#3f7a28` 改回 `#529b2e`
 * 2. **用同一份解析出来的值算对比度** —— 防止有人填一个「看起来对但
 *    实际不达标」的新值（字面值断言拦不住这种情况）
 *
 * 两条断言合起来 = 「既没被改回去，且新值也达标」。
 *
 * ## 对比度算法（WCAG 2.1）
 *
 * sRGB → 线性化（阈值 0.03928）→ 相对亮度
 * `L = 0.2126R + 0.7152G + 0.0722B` → 对比度 `(L_light + 0.05) / (L_dark + 0.05)`
 */

/** 令牌表绝对路径 —— vitest 跑在类浏览器环境，用 process.cwd()（= frontend/）拼绝对路径 */
const TOKENS_PATH = resolve(process.cwd(), 'src/styles/tokens.css')

/** 令牌表全文 */
const tokensCss = readFileSync(TOKENS_PATH, 'utf-8')

/**
 * 解析出全部 `--color-*` token 的字面值
 *
 * ⚠️ 只取第一处声明 —— `:root` 里每个 token 只声明一次，
 *    后面的重复（如果有）不算数，避免被覆盖声明蒙混过关。
 */
function parseTokens(css: string): Map<string, string> {
  const map = new Map<string, string>()
  // 匹配 `--name: #hex;`（只取 3/6 位十六进制，够用且格式可控）
  const re = /--([\w-]+):\s*(#[0-9a-fA-F]{3,6})\s*;/g
  let m: RegExpExecArray | null
  while ((m = re.exec(css)) !== null) {
    if (!map.has(m[1])) map.set(m[1], m[2].toLowerCase())
  }
  return map
}

const tokens = parseTokens(tokensCss)

/** 取 token 值 —— 缺失时直接失败，测试里不需要「宽容」 */
function token(name: string): string {
  const value = tokens.get(name)
  if (!value) throw new Error(`tokens.css 里缺少 --${name}`)
  return value
}

/** 十六进制 → RGB 三元组 */
function toRgb(hex: string): [number, number, number] {
  let h = hex.slice(1)
  if (h.length === 3) h = h.split('').map((c) => c + c).join('')
  return [
    parseInt(h.slice(0, 2), 16),
    parseInt(h.slice(2, 4), 16),
    parseInt(h.slice(4, 6), 16),
  ]
}

/** 单通道 sRGB → 线性亮度 */
function linearize(channel: number): number {
  const c = channel / 255
  return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4)
}

/** 相对亮度 */
function relativeLuminance(hex: string): number {
  const [r, g, b] = toRgb(hex)
  return 0.2126 * linearize(r) + 0.7152 * linearize(g) + 0.0722 * linearize(b)
}

/** 两个色值的对比度 */
function contrastRatio(a: string, b: string): number {
  const la = relativeLuminance(a)
  const lb = relativeLuminance(b)
  const [light, dark] = la >= lb ? [la, lb] : [lb, la]
  return (light + 0.05) / (dark + 0.05)
}

/**
 * 每个状态标签的「底色 token / 文字色 token」
 *
 * ⚠️ 底色与文字色的配对是**设计上的约定**（设计基调 v1.2 §2.2.1），
 *    不是随便配的 —— 配错组合测试就红，这正是它要守的东西。
 */
const LABEL_PAIRS: ReadonlyArray<{
  state: string
  bgToken: string
  fgToken: string
  expectedBg: string
  expectedFg: string
}> = [
  { state: '公开', bgToken: 'color-success-light-9', fgToken: 'color-public-on-light', expectedBg: '#f0f9eb', expectedFg: '#3f7a28' },
  { state: '私有', bgToken: 'color-warning-light-9', fgToken: 'color-private-on-light', expectedBg: '#fdf6ec', expectedFg: '#8a5a12' },
  { state: '继承', bgToken: 'color-inherit-light-9', fgToken: 'color-inherit-on-light', expectedBg: '#eaf2fd', expectedFg: '#2861aa' },
  { state: '阻断', bgToken: 'color-blocked-light-9', fgToken: 'color-blocked-on-light', expectedBg: '#f2eeff', expectedFg: '#6534d6' },
  { state: '草稿', bgToken: 'color-info-light-9', fgToken: 'color-draft-on-light', expectedBg: '#f4f4f5', expectedFg: '#606266' },
]

describe('状态色 token —— 字面值', () => {
  it('7 个新增/调整的 token 存在且取值与裁决一致', () => {
    expect(token('color-public-on-light')).toBe('#3f7a28')
    expect(token('color-private-on-light')).toBe('#8a5a12')
    expect(token('color-draft-on-light')).toBe('#606266')
    expect(token('color-inherit-on-light')).toBe('#2861aa')
    expect(token('color-blocked-on-light')).toBe('#6534d6')
    expect(token('color-inherit-light-9')).toBe('#eaf2fd')
  })

  it('继承色本体仍是蓝 #409eff（语义色相没变）', () => {
    expect(token('color-inherit')).toBe('#409eff')
  })

  it('阻断紫本体仍是 #7c4dff（语义色相没变）', () => {
    expect(token('color-blocked')).toBe('#7c4dff')
  })
})

describe('状态标签对比度 —— WCAG AA 4.5:1', () => {
  it.each(LABEL_PAIRS)('$state：底色/文字色 token 取值正确', ({ bgToken, fgToken, expectedBg, expectedFg }) => {
    expect(token(bgToken)).toBe(expectedBg)
    expect(token(fgToken)).toBe(expectedFg)
  })

  it.each(LABEL_PAIRS)('$state：浅底上文字对比度 ≥ 4.5:1', ({ bgToken, fgToken }) => {
    const ratio = contrastRatio(token(fgToken), token(bgToken))
    expect(ratio, `${fgToken} on ${bgToken} = ${ratio.toFixed(2)}:1`).toBeGreaterThanOrEqual(4.5)
  })

  it.each(LABEL_PAIRS)('$state：落到白底卡片上对比度 ≥ 4.5:1', ({ fgToken }) => {
    // 标签可能落在白底卡片 / 白底表格行上 —— 底色没了，只剩白底
    const ratio = contrastRatio(token(fgToken), '#ffffff')
    expect(ratio, `${fgToken} on #ffffff = ${ratio.toFixed(2)}:1`).toBeGreaterThanOrEqual(4.5)
  })

  it('语义主色本身在浅底上**不**达标 —— 说明为什么必须有 on-light 系列', () => {
    // 守住「语义主色不能当浅底文字色」这条规则的依据
    expect(contrastRatio(token('color-success'), token('color-success-light-9'))).toBeLessThan(4.5)
    expect(contrastRatio(token('color-warning'), token('color-warning-light-9'))).toBeLessThan(4.5)
    expect(contrastRatio(token('color-info'), token('color-info-light-9'))).toBeLessThan(4.5)
    expect(contrastRatio(token('color-blocked'), token('color-blocked-light-9'))).toBeLessThan(4.5)
  })
})

/**
 * 阶段三 UI 稿补充的三处对比度
 *
 * | 场景 | 修前 | 修后 |
 * | --- | --- | --- |
 * | 保存状态「有未保存的修改」（白底） | `--color-warning` #E6A23C → **2.28:1** ❌ | `--color-private-on-light` #8A5A12 → **5.91:1** ✅ |
 * | `.tag-color-danger` 文字（浅红底） | `--color-danger` #F56C6C → **~2.9:1** ❌ | `--color-text-primary` #303133 → **11.6:1** ✅ |
 * | `.tag-cloud__tag--danger` 文字（白底） | `--color-danger` #F56C6C → **~3.1:1** ❌ | `--color-text-primary` #303133 → **11.6:1** ✅ |
 *
 * ⚠️ **保存状态这一处最要紧** —— 它是整个编辑器里最需要被看清的一个字，
 *    却是全站对比度最差的一处。
 */
describe('阶段三 UI 稿 —— 三处补修的对比度', () => {
  it('保存状态的「有未保存的修改」用 --color-private-on-light，在白底上 ≥ 4.5:1', () => {
    const ratio = contrastRatio(token('color-private-on-light'), '#ffffff')
    expect(ratio, `--color-private-on-light on #ffffff = ${ratio.toFixed(2)}:1`).toBeGreaterThanOrEqual(4.5)
  })

  it('⚠️ --color-warning 在白底上**不**达标 —— 这正是不能拿它当保存状态文字色的原因', () => {
    const ratio = contrastRatio(token('color-warning'), '#ffffff')
    expect(ratio, `--color-warning on #ffffff = ${ratio.toFixed(2)}:1`).toBeLessThan(4.5)
  })

  it('.tag-color-danger 的文字色（浅红底）≥ 4.5:1', () => {
    const ratio = contrastRatio(token('color-text-primary'), token('color-danger-light-9'))
    expect(ratio, `--color-text-primary on --color-danger-light-9 = ${ratio.toFixed(2)}:1`)
      .toBeGreaterThanOrEqual(4.5)
  })

  it('.tag-cloud__tag--danger 的文字色（白底）≥ 4.5:1', () => {
    const ratio = contrastRatio(token('color-text-primary'), '#ffffff')
    expect(ratio, `--color-text-primary on #ffffff = ${ratio.toFixed(2)}:1`).toBeGreaterThanOrEqual(4.5)
  })

  it('⚠️ --color-danger 在白底与浅红底上都**不**达标 —— 不能当文字色', () => {
    expect(contrastRatio(token('color-danger'), '#ffffff')).toBeLessThan(4.5)
    expect(contrastRatio(token('color-danger'), token('color-danger-light-9'))).toBeLessThan(4.5)
  })
})
