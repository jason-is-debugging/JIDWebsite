import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { nextTick, type App } from 'vue'
import PermissionPanel from '@/components/admin/PermissionPanel.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { DriveNodeDetail } from '@/types/drive'

/**
 * 权限面板的「保存中」状态
 *
 * ## 曾经的 bug
 *
 * `saving` 是组件内部的 `ref`，`handleSave` 里置 true 后**再也没复位**：
 *
 * ```ts
 * function handleSave(): void {
 *   if (!props.detail || !dirty.value || saving.value) return
 *   saving.value = true
 *   emit('save', draft.value)
 * }
 * ```
 *
 * `save` 事件是「发射后不管」的 —— 组件自己不知道请求什么时候结束。
 * 于是 `saving` 永远停在 true → 「保存权限」按钮永久 `is-loading` 且 disabled
 * → **管理员第一次保存后再也无法保存任何权限**。
 *
 * ## 现在的做法
 *
 * `saving` 由**页面层**持有并作为 prop 传进来。
 * 页面层知道请求何时结束（成功或失败都能在 `finally` 里复位）。
 */

const baseDetail: DriveNodeDetail = {
  id: 5,
  parentId: 1,
  name: 'media',
  kind: 'dir',
  path: 'media',
  size: 0,
  mime: null,
  permission: 'inherit',
  effectivePermission: 'public',
  permissionSource: 'inherited',
  permissionSourceNodeId: 1,
  permissionSourceNodeName: '根目录',
  permissionSourcePath: '',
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

function mountPanel(props: { detail: DriveNodeDetail | null; saving?: boolean }) {
  return mount(PermissionPanel, {
    props: { loading: false, ...props },
    global: { plugins: [{ install(app: App) { setupElementPlus(app) } }] },
  })
}

async function flush(): Promise<void> {
  await nextTick()
  await new Promise((r) => setTimeout(r, 30))
  await nextTick()
}

describe('权限面板 —— 保存中状态由页面层控制', () => {
  it('saving=true 时「保存权限」按钮是 loading 且 disabled', async () => {
    const w = mountPanel({ detail: baseDetail, saving: true })
    const save = w.find('.permission-panel__foot button')

    expect(save.classes()).toContain('is-loading')
    expect(save.attributes('disabled')).toBeDefined()
  })

  it('保存后 saving 变 false → 按钮恢复可用（不会再永久卡住）', async () => {
    const w = mountPanel({ detail: baseDetail, saving: false })

    // 改成私有 → 变脏
    const privateOpt = w.findAll('.permission-panel__option').find((o) => o.text().includes('私有'))!
    await privateOpt.trigger('click')
    await flush()

    // 页面层把 saving 置 true（请求中）
    await w.setProps({ saving: true })
    await flush()
    expect(w.find('.permission-panel__foot button').classes()).toContain('is-loading')

    // 请求结束 → saving 复位 → 按钮恢复可用
    await w.setProps({ saving: false })
    await flush()
    const save = w.find('.permission-panel__foot button')
    expect(save.classes()).not.toContain('is-loading')
    expect(save.attributes('disabled')).toBeUndefined()
  })

  it('保存失败时（saving 从 true 回到 false）也能继续再保存', async () => {
    const w = mountPanel({ detail: baseDetail, saving: false })

    const privateOpt = w.findAll('.permission-panel__option').find((o) => o.text().includes('私有'))!
    await privateOpt.trigger('click')
    await flush()

    await w.setProps({ saving: true })
    await flush()
    await w.setProps({ saving: false })
    await flush()

    // 还能再点一次保存（按钮没被永久 disable）
    const save = w.find('.permission-panel__foot button')
    expect(save.attributes('disabled')).toBeUndefined()
    await save.trigger('click')
    await flush()
    // 事件被抛出
    expect(w.emitted('save')).toBeTruthy()
  })

  it('详情对象换新 → 草稿同步，dirty 复位为 false', async () => {
    const w = mountPanel({ detail: baseDetail, saving: false })

    const privateOpt = w.findAll('.permission-panel__option').find((o) => o.text().includes('私有'))!
    await privateOpt.trigger('click')
    await flush()

    // 保存成功后页面层换上新详情（permission 已是 private）
    await w.setProps({ detail: { ...baseDetail, permission: 'private' } })
    await flush()

    // 草稿同步了 → 没有未保存改动 → 按钮 disabled
    const save = w.find('.permission-panel__foot button')
    expect(save.attributes('disabled')).toBeDefined()
  })

  it('未选中节点时不发 save', async () => {
    const w = mountPanel({ detail: null, saving: false })
    expect(w.emitted('save')).toBeUndefined()
  })
})
