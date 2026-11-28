import { describe, it, expect, vi } from 'vitest'
import { mount, type VueWrapper } from '@vue/test-utils'
import { nextTick, type App } from 'vue'
import DriveTree from '@/components/common/DriveTree.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { DriveTreeNode, DriveTreeResponse } from '@/types/drive'

/**
 * 网盘目录树渲染回归测试
 *
 * ## 锁住两个真实 bug
 *
 * ### bug A：`/drive` 整页被清空（P0）
 *
 * `ElTree` 漏注册 → Vue 把 `<el-tree>` 当原生自定义元素 →
 * 它的具名插槽一起失效 → `<template #default="{ data }">` 变成
 * 对原生元素的属性解构 → 渲染期抛
 * `TypeError: Cannot destructure property 'data' of 'undefined'`
 * → 异常沿组件树冒泡 → Vue 拆掉整棵组件树 → **整个 `#app` 被清空**。
 *
 * 表现：首帧画出来、随后整页空白，控制台还不一定有 unhandled error。
 *
 * ⚠️ 这个 bug **单测抓不到**（纯渲染期问题），所以这里用
 *    「挂载 + 断言 DOM 非空 + 断言没抛异常」的方式复现并锁住。
 *
 * ### bug B：树不渲染出子节点（P1）
 *
 * `:data="[]"` 每次重渲染都产生**新的空数组** → el-tree 内部的
 * `watch(() => props.data)` 触发 → `store.setData([])` →
 * `root.setData([])` 里 `this.childNodes = []`
 * → **把刚加载出来的懒加载子节点全部清掉**。
 *
 * 表现：接口明明返回了 `media`，树却永远显示「No Data」。
 */

const ROOT_ID = 1

/** 测试用的子节点 */
const media: DriveTreeNode = {
  id: 2,
  parentId: ROOT_ID,
  name: 'media',
  kind: 'dir',
  hasChildren: true,
  createdAt: '2026-11-28T00:00:00Z',
  updatedAt: '2026-11-28T00:00:00Z',
}

/** 访客树接口的假实现 */
function fakeTreeApi(items: DriveTreeNode[] = [media]): () => Promise<DriveTreeResponse> {
  return () =>
    Promise.resolve({
      node: {
        id: ROOT_ID,
        parentId: null,
        name: '根目录',
        kind: 'dir',
        hasChildren: false,
        createdAt: '2026-11-28T00:00:00Z',
        updatedAt: '2026-11-28T00:00:00Z',
      },
      items,
    })
}

/** 挂载 DriveTree，并带上真实的 Element Plus 注册 */
function mountTree(treeApi = fakeTreeApi()): VueWrapper {
  return mount(DriveTree, {
    props: { mode: 'visitor', treeApi },
    global: {
      plugins: [
        {
          install(app: App) {
            setupElementPlus(app)
          },
        },
      ],
    },
  })
}

/** 等懒加载的请求落地并让 Vue 完成渲染 */
async function flush(): Promise<void> {
  await nextTick()
  await new Promise((r) => setTimeout(r, 50))
  await nextTick()
}

describe('DriveTree 渲染', () => {
  it('bug A：挂载后不会因插槽解构抛错，DOM 保持非空', async () => {
    const errorHandler = vi.fn()
    const wrapper = mount(DriveTree, {
      props: { mode: 'visitor', treeApi: fakeTreeApi() },
      global: {
        plugins: [
          {
            install(app: App) {
              setupElementPlus(app)
            },
          },
        ],
        config: { errorHandler },
      },
    })
    await flush()

    // 渲染期抛错会让 Vue 拆掉整棵组件树 —— 这里断言没有发生
    expect(errorHandler).not.toHaveBeenCalled()
    expect(wrapper.element.innerHTML.length).toBeGreaterThan(0)
    // el-tree 必须被当成真正的组件渲染，而不是原生 <el-tree> 标签
    expect(wrapper.find('.el-tree').exists()).toBe(true)
    expect(wrapper.find('el-tree').exists()).toBe(false)
  })

  it('bug B：懒加载出来的子节点真的渲染进了 DOM', async () => {
    const wrapper = mountTree()
    await flush()

    const labels = wrapper.findAll('.drive-tree__node-label').map((n) => n.text())
    expect(labels).toContain('media')
    // 「No Data」空态不应该出现
    expect(wrapper.find('.el-tree__empty-text').exists()).toBe(false)
  })

  it('bug B：组件自身状态更新不会把已加载的子节点清掉', async () => {
    // 本组件每次加载都会换新 nodeMap / failedIds / loadedChildCounts 引用，
    // 触发自身重渲染 —— 这正是曾经把树清空的那条路径
    const wrapper = mountTree()
    await flush()
    expect(wrapper.findAll('.drive-tree__node-label')).toHaveLength(1)

    // 强制再走一轮「换新引用」的重渲染
    await wrapper.setProps({ title: '网盘（改标题）' })
    await flush()

    const labels = wrapper.findAll('.drive-tree__node-label').map((n) => n.text())
    expect(labels).toContain('media')
  })

  it('懒加载失败时也能渲染出错误提示，不会卡在空树', async () => {
    const failing = () => Promise.reject(new Error('boom'))
    const wrapper = mountTree(failing)
    await flush()

    expect(wrapper.find('.drive-tree__state-text').text()).toBe('目录加载失败')
  })

  it('isLeaf 映射保持取反 —— 目录不会被当成叶子', async () => {
    const wrapper = mountTree()
    await flush()

    // 目录节点应该带展开箭头（不是叶子）
    const expandIcon = wrapper.find('.el-tree-node__expand-icon')
    expect(expandIcon.exists()).toBe(true)
    expect(expandIcon.classes()).not.toContain('is-leaf')
  })
})
