import { describe, it, expect } from 'vitest'
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { join } from 'node:path'

/**
 * 漏注册 Element Plus 组件的守卫测试。
 *
 * ## 为什么需要这个测试
 *
 * `src/plugins/element-plus.ts` 显式注册 Element Plus 组件。
 * 漏注册一个的后果不是「报个错」，而是：
 *
 *   1. Vue 把 `<el-tree>` 当成**原生自定义元素**渲染
 *   2. 未注册组件的**具名插槽一起失效** ——
 *      `<template #default="{ data }">` 变成对原生元素的属性解构
 *   3. 渲染期抛 `TypeError: Cannot destructure property 'data' of 'undefined'`
 *   4. 异常沿组件树冒泡 → Vue 拆掉整棵组件树 → **整个 `#app` 被清空**
 *
 * 表现是「首帧画出来、随后整页空白」，控制台还不一定有 unhandled error ——
 * 实测时很容易误判成「页面没崩」或「CDP 求值时机问题」。
 *
 * 所以这个检查必须自动化，靠人肉记住「新增组件要同步改注册表」不可靠。
 */

const SRC = 'src'

/** 递归收集所有 .vue 文件 */
function collectVueFiles(dir: string): string[] {
  const out: string[] = []
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry)
    if (statSync(full).isDirectory()) {
      out.push(...collectVueFiles(full))
    } else if (entry.endsWith('.vue')) {
      out.push(full)
    }
  }
  return out
}

/** 从插件文件里提取已注册的组件名（ElXxx → el-xxx） */
function readRegisteredComponents(): Set<string> {
  const source = readFileSync('src/plugins/element-plus.ts', 'utf8')
  const names = source.match(/\bEl[A-Z][A-Za-z]*\b/g) ?? []
  const set = new Set<string>()
  for (const name of names) {
    const body = name.slice(2)
    set.add('el-' + body.replace(/(?<!^)(?=[A-Z])/g, '-').toLowerCase())
  }
  return set
}

describe('Element Plus 组件注册完整性', () => {
  it('模板里用到的每一个 el-* 组件都已注册', () => {
    const registered = readRegisteredComponents()

    const used = new Set<string>()
    const perFile: Record<string, string[]> = {}

    for (const file of collectVueFiles(SRC)) {
      const content = readFileSync(file, 'utf8')
      const found = content.match(/<el-[a-z][a-z-]*/g) ?? []
      perFile[file] = [...new Set(found.map((t) => t.slice(1)))]
      perFile[file].forEach((tag) => used.add(tag))
    }

    const missing = [...used].filter((tag) => !registered.has(tag)).sort()

    expect(
      missing,
      `以下组件在模板中用到但没有在 src/plugins/element-plus.ts 注册：` +
        `\n${missing.join('\n')}\n\n` +
        `漏注册不会报错 —— 组件会退化成原生自定义元素，` +
        `具名插槽同时失效，渲染期抛 TypeError，Vue 拆掉整棵组件树，` +
        `表现为「页面渲染成一帧后整块消失」。\n` +
        `请在 src/plugins/element-plus.ts 里补上对应的 El 组件。`,
    ).toEqual([])

    // 顺带确认这个测试本身有效 —— 至少扫到了一批组件
    expect(used.size).toBeGreaterThan(10)
  })
})
