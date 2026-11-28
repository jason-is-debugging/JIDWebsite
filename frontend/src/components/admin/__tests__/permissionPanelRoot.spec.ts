import { describe, it, expect } from 'vitest'
import { mount } from '@vue/test-utils'
import { type App } from 'vue'
import PermissionPanel from '@/components/admin/PermissionPanel.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { DriveNodeDetail } from '@/types/drive'

/**
 * 根目录的权限保护
 *
 * ## 为什么这个测试存在
 *
 * 契约 §2.2：根节点（`id = 1`）的权限**恒为 public，不可修改**。
 * 后端 `require_mutable` 对根节点的任何写操作都返回 `50005`。
 *
 * ⚠️ 但**前端原本没挡** —— 权限面板的三选一在根节点上照样能点，
 *    点「私有」后「保存权限」按钮变 enabled → 提交 → 后端拒 →
 *    管理员只看到一条「根目录不能执行该操作」的红条，
 *    而 UI 上完全看不出这个操作是禁止的。
 *
 * 前端模块设计 §七 h 与 UI 设计 §3.3.3 都要求「前端直接禁用」。
 *
 * ## 注意
 *
 * 根节点在**常规 UI 路径下不可选中**（它不是列表行、树里也不渲染根本身），
 * 所以这是个**防御性**修复 —— 组件是共用的，不能假设调用方永远不传根节点。
 */

/** 根节点详情 */
const rootDetail: DriveNodeDetail = {
  id: 1,
  parentId: null,
  name: '根目录',
  kind: 'dir',
  path: '',
  size: 0,
  mime: null,
  permission: 'public',
  effectivePermission: 'public',
  permissionSource: 'self',
  permissionSourceNodeId: null,
  permissionSourceNodeName: null,
  permissionSourcePath: null,
  blockedByNodeId: null,
  blockedByNodeName: null,
  blockedByNodePath: null,
  sortOrder: 0,
  createdAt: '',
  updatedAt: '',
  ancestors: [],
  downloadUrl: null,
  contentUrl: null,
}

/** 普通节点详情 */
const normalDetail: DriveNodeDetail = {
  ...rootDetail,
  id: 5,
  parentId: 1,
  name: 'media',
  path: 'media',
  permission: 'inherit',
  effectivePermission: 'public',
  permissionSource: 'inherited',
  permissionSourceNodeId: 1,
}

function mountPanel(detail: DriveNodeDetail) {
  return mount(PermissionPanel, {
    props: { detail, loading: false },
    global: { plugins: [{ install(app: App) { setupElementPlus(app) } }] },
  })
}

describe('权限面板 —— 根目录保护', () => {
  it('根目录：三个选项按钮都是 disabled', () => {
    const w = mountPanel(rootDetail)
    const options = w.findAll('.permission-panel__option')

    expect(options.length).toBe(3)
    for (const opt of options) {
      expect(opt.attributes('disabled')).toBeDefined()
    }
  })

  it('根目录：点「私有」不会改变草稿值', async () => {
    const w = mountPanel(rootDetail)
    const privateOpt = w
      .findAll('.permission-panel__option')
      .find((o) => o.text().includes('私有'))!

    await privateOpt.trigger('click')

    // 草稿仍是根节点原本的 public —— 没有被改成 private
    expect(w.findAll('.permission-panel__option')[0].classes()).toContain(
      'permission-panel__option--on',
    )
  })

  it('根目录：「保存权限」按钮始终 disabled', () => {
    const w = mountPanel(rootDetail)
    const save = w.find('.permission-panel__foot button')

    expect(save.attributes('disabled')).toBeDefined()
  })

  it('根目录：显示「根目录恒为公开，权限不可修改」的说明', () => {
    const w = mountPanel(rootDetail)
    expect(w.find('.permission-panel__hint--locked').text()).toContain('根目录恒为公开')
  })

  it('普通节点：选项可用、保存按钮逻辑正常', async () => {
    const w = mountPanel(normalDetail)
    const options = w.findAll('.permission-panel__option')

    for (const opt of options) {
      expect(opt.attributes('disabled')).toBeUndefined()
    }

    // 点「私有」→ 草稿改变 → 「保存权限」变为 enabled
    const privateOpt = options.find((o) => o.text().includes('私有'))!
    await privateOpt.trigger('click')

    const save = w.find('.permission-panel__foot button')
    expect(save.attributes('disabled')).toBeUndefined()
  })
})
