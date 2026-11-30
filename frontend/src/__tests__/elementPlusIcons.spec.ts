import { describe, expect, it } from 'vitest'
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { createApp, h, defineComponent } from 'vue'
import { mount } from '@vue/test-utils'
import { setupElementPlus } from '@/plugins/element-plus'

/**
 * Element Plus 图标注册完整性回归（2026-11-30 生产缺陷）
 *
 * ## 曾经的 bug
 *
 * 项目里图标是**按名字字符串**引用的，不是按组件引用：
 *
 * ```vue
 * <component :is="ICONS[variant]" />   ICONS = { public: 'Select', inherit: 'Share', ... }
 * ```
 *
 * 字符串走的是 Vue 的**全局组件名解析** —— 只有 `app.component('Select', ...)`
 * 注册过才有效。而 `setupElementPlus` 只注册了 22 个 UI 组件，
 * **一个图标都没注册**，`@element-plus/icons-vue` 甚至没装。
 *
 * ## 为什么后果是「图标整个消失」而不是「图标小一点」
 *
 * 未注册的组件会退化成**原生自定义元素** `<select>` / `<share>`：
 *
 * 1. 不渲染 SVG —— 图标彻底没了
 * 2. 自定义元素默认 `display: inline`、**高度为 0** —— 图标区域塌陷
 * 3. ⚠️ `Select` 恰好和 HTML 原生标签 `<select>` 同名 ——
 *    退化成原生元素后浏览器会把它当**表单控件**渲染，
 *    宽度被撑开、能被选中、能提交
 * 4. 行盒高度变化 → 同行元素的基线跟着错位
 *
 * 实测（修复前）：权限标签里「继承」的图标高度是 **0**，
 * 导致它与「公开」标签的 top 差 **1.8px** —— 视觉上「继承」明显偏低。
 *
 * ## 为什么这个 bug 特别难发现
 *
 * Vue 对未解析的组件**不报错**（只在 dev 模式给一条 warning），
 * 页面照常渲染，只是图标不见了。很容易被当成「图标库没这个图标」
 * 或者「设计本来就这样」而放过。
 *
 * ## 测什么
 *
 * 1. **静态扫描**：把项目里用到的图标名全部收集起来，
 *    断言每一个都在 `ICON_COMPONENTS` 里注册了
 * 2. **导出校验**：注册的图标名必须真的从 `@element-plus/icons-vue` 导出
 * 3. **渲染验证**：真挂载 `PermissionTag`，断言图标真的渲染成 `<svg>`，
 *    且不是原生自定义元素
 */

/** 递归收集所有 .vue / .ts 文件 */
function collectSourceFiles(dir: string): string[] {
  const out: string[] = []
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry)
    if (statSync(full).isDirectory()) {
      out.push(...collectSourceFiles(full))
    } else if (entry.endsWith('.vue') || entry.endsWith('.ts')) {
      out.push(full)
    }
  }
  return out
}

/**
 * 收集项目里用到的图标组件名
 *
 * ⚠️ **只认两种确切的引用形式**，不做启发式猜测 ——
 *    猜测会把 `SOCIAL_LINK_KIND_LABELS` 的值（'GitHub' / 'Email' / 'RSS'）
 *    这类**文案**也扫进来，测试就成了噪音。
 *
 * 形式 1：模板里直接写图标组件
 *   `<el-icon class="x"><Folder /></el-icon>`
 * 形式 2：图标名字符串表的值
 *   - `ICONS` / `SOCIAL_LINK_KIND_ICONS` 这类**整张表**的值
 *   - `icon: 'Setting'` / `icon: 'Memo'` 这种**单个键值对**
 */
function collectUsedIconNames(): Set<string> {
  const names = new Set<string>()
  const src = 'src'

  for (const file of collectSourceFiles(src)) {
    // ⚠️ 跳过测试目录 —— 测试文件里的示例代码会污染扫描结果
    if (file.includes('__tests__') || file.includes('.spec.')) continue

    const content = readFileSync(file, 'utf-8')

    // 形式 1：<el-icon ...><ComponentName /></el-icon>
    // 只取紧跟在 <el-icon> 开标签之后的第一个组件名
    for (const m of content.matchAll(/<el-icon[^>]*>\s*<([A-Z][A-Za-z]*)[\s/>]/g)) {
      names.add(m[1])
    }

    // 形式 2a：整张图标表的值
    // 形如 `const ICONS = { public: 'Select', ... }` / `SOCIAL_LINK_KIND_ICONS = { ... }`
    for (const m of content.matchAll(/const\s+\w*ICONS\w*\s*[:=][\s\S]*?\{([\s\S]*?)\}/g)) {
      for (const v of m[1].matchAll(/:\s*'([A-Z][A-Za-z]+)'/g)) {
        names.add(v[1])
      }
    }

    // 形式 2b：单个 icon 键值对 —— `icon: 'Setting'`
    for (const m of content.matchAll(/\bicon:\s*'([A-Z][A-Za-z]+)'/g)) {
      names.add(m[1])
    }
  }
  return names
}

/** 从插件文件里提取已注册的图标组件名 */
function readRegisteredIconNames(): Set<string> {
  const source = readFileSync('src/plugins/element-plus.ts', 'utf-8')
  const block = source.match(/const ICON_COMPONENTS = \[([\s\S]*?)\]/)?.[1] ?? ''
  const names = new Set<string>()
  for (const m of block.matchAll(/^\s*([A-Z][A-Za-z]+),?\s*$/gm)) {
    names.add(m[1])
  }
  return names
}

describe('Element Plus 图标注册完整性', () => {
  it('项目里用到的每一个图标名都已注册', () => {
    const registered = readRegisteredIconNames()
    const used = collectUsedIconNames()

    // 顺带确认这个测试本身有效
    expect(used.size, '没扫到任何图标名 —— 扫描规则可能失效了').toBeGreaterThan(5)

    const missing = [...used].filter((name) => !registered.has(name)).sort()

    expect(
      missing,
      `以下图标在项目里用到但没有在 src/plugins/element-plus.ts 的 ICON_COMPONENTS 里注册：\n` +
        `${missing.join('\n')}\n\n` +
        '漏注册不会报错 —— 组件会退化成原生自定义元素，图标整个消失，\n' +
        '而且自定义元素高度为 0，会把同行元素的基线带偏（行内出现错位）。\n' +
        `⚠️ 特别小心 'Select' —— 它和 HTML 原生 <select> 同名，\n` +
        '退化成原生元素后会变成一个能提交的真表单控件。\n' +
        '请在 src/plugins/element-plus.ts 里补上对应的图标组件。',
    ).toEqual([])
  })

  it('ICON_COMPONENTS 里的图标都真实从 @element-plus/icons-vue 导出', () => {
    const registered = readRegisteredIconNames()
    const types = readFileSync(
      'node_modules/@element-plus/icons-vue/dist/types/components/index.d.ts',
      'utf-8',
    )

    // 形如 `export { default as Share } from './share.vue';`
    const exported = new Set(
      [...types.matchAll(/export \{ default as ([A-Za-z]+) \}/g)].map((m) => m[1]),
    )

    const missing = [...registered].filter((name) => !exported.has(name))

    expect(
      missing,
      `这些图标名在 @element-plus/icons-vue 里不存在：\n${missing.join('\n')}\n\n` +
        '拼错名字会让 setupElementPlus 启动就抛错。',
    ).toEqual([])
  })
})

describe('Element Plus 图标渲染', () => {
  it('PermissionTag 的图标渲染成 svg，不是原生自定义元素', async () => {
    const PermissionTag = (await import('@/components/common/PermissionTag.vue')).default

    const wrapper = mount(PermissionTag, {
      props: { variant: 'inherit', size: 'sm' },
      global: { plugins: [{ install: setupElementPlus }] },
    })

    // 图标必须渲染成 svg
    const svg = wrapper.find('svg')
    expect(svg.exists(), '图标没有渲染成 svg —— 说明图标组件没注册').toBe(true)

    // 不能是退化的原生自定义元素
    expect(wrapper.find('share').exists()).toBe(false)
    expect(wrapper.find('select').exists()).toBe(false)
  })

  it('所有 4 种 variant 的图标都能渲染', async () => {
    const PermissionTag = (await import('@/components/common/PermissionTag.vue')).default
    const variants = ['public', 'private', 'inherit', 'blocked'] as const

    for (const variant of variants) {
      const wrapper = mount(PermissionTag, {
        props: { variant, size: 'sm' },
        global: { plugins: [{ install: setupElementPlus }] },
      })
      expect(wrapper.find('svg').exists(), `${variant} 的图标没渲染`).toBe(true)
    }
  })

  it('setupElementPlus 注册了图标组件 —— app.component 能查到', () => {
    const app = createApp(defineComponent({ render: () => h('div') }))
    setupElementPlus(app)

    // 图标是按名字字符串引用的，全局注册表里必须有
    expect(app.component('Select')).toBeTruthy()
    expect(app.component('Share')).toBeTruthy()
    expect(app.component('Folder')).toBeTruthy()
    // ElIcon 组件本身也要在
    expect(app.component('ElIcon')).toBeTruthy()
  })
})
