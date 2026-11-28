import { describe, it, expect, vi, beforeEach } from 'vitest'
import { mount } from '@vue/test-utils'
import { nextTick, type App } from 'vue'
import DriveMoveDialog from '@/components/admin/DriveMoveDialog.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { DriveNodeAdmin } from '@/types/drive'

/**
 * 通用移动对话框的**目标目录选择器**
 *
 * ## 曾经的 bug
 *
 * 对话框标题叫「移动节点」，下面有个「目标目录」下拉 ——
 * 但下拉里**只有「根目录」一项**，是写死的 `<option :value="ROOT_ID">`。
 *
 * ```html
 * <select id="drive-move-target" v-model.number="target">
 *   <option :value="ROOT_ID">根目录（对访客公开）</option>
 * </select>
 * ```
 *
 * 于是「移动」这个能力**实际不可用** —— 无论管理员怎么选，目标都是根目录。
 *
 * ## 现在的做法
 *
 * 目标目录换成 `el-tree-select` + **懒加载**：
 * 展开哪层才请求哪层（契约 §1.1 的树本来就是懒加载的），
 * 而且**只列目录**（契约 §1.7 要求目标是目录）。
 *
 * ⚠️ **断言方式** —— `el-dialog` 用了 `append-to-body`，
 *    内容被 teleport 到 `document.body`，不在 wrapper 里。
 *    所以要用 `document.querySelector` 查，不能用 `wrapper.find`。
 */

/* ---------------- mock ---------------- */

const mockGetAdminTree = vi.fn()

vi.mock('@/api/driveAdmin', () => ({
  getAdminTree: (...args: unknown[]) => mockGetAdminTree(...args),
  getAdminChildren: vi.fn(),
  getAdminNode: vi.fn(),
  moveDriveNode: vi.fn(),
  setDrivePermission: vi.fn(),
  createDriveFolder: vi.fn(),
  renameDriveNode: vi.fn(),
  deleteDriveNode: vi.fn(),
  batchSetPermission: vi.fn(),
}))

/* ---------------- 夹具 ---------------- */

const node: DriveNodeAdmin = {
  id: 12,
  parentId: 1,
  name: 'secret.txt',
  kind: 'file',
  path: 'private-stuff/secret.txt',
  size: 1024,
  mime: 'text/plain',
  permission: 'public',
  effectivePermission: 'private',
  permissionSource: 'self',
  permissionSourceNodeId: null,
  permissionSourceNodeName: null,
  permissionSourcePath: null,
  blockedByNodeId: 30,
  blockedByNodeName: 'private-stuff',
  blockedByNodePath: 'private-stuff',
  sortOrder: 0,
  createdAt: '',
  updatedAt: '',
}

async function flush(): Promise<void> {
  await nextTick()
  await new Promise((r) => setTimeout(r, 50))
  await nextTick()
}

function mountDialog() {
  return mount(DriveMoveDialog, {
    props: {
      modelValue: true,
      node,
      submitting: false,
    },
    attachTo: document.body,
    global: { plugins: [{ install(app: App) { setupElementPlus(app) } }] },
  })
}

/** 弹窗里的按钮 —— 按文字找 */
function dialogButton(text: string): HTMLButtonElement | null {
  const buttons = Array.from(document.querySelectorAll<HTMLButtonElement>('.el-dialog button'))
  return buttons.find((b) => (b.textContent ?? '').trim() === text) ?? null
}

/**
 * 打开目标目录的下拉
 *
 * ⚠️ `el-tree-select` 的外层是 `.el-select`，下拉面板在 popper 容器里。
 */
async function openTargetDropdown(): Promise<void> {
  const input = document.querySelector('.drive-move__select input') as HTMLInputElement
  input.dispatchEvent(new FocusEvent('focus'))
  input.dispatchEvent(new MouseEvent('click', { bubbles: true }))
  await flush()
}

beforeEach(() => {
  vi.clearAllMocks()
  document.body.innerHTML = ''
  mockGetAdminTree.mockResolvedValue({
    node: { id: 1, parentId: null, name: '根目录', kind: 'dir', hasChildren: true },
    items: [
      {
        id: 30,
        parentId: 1,
        name: 'private-stuff',
        kind: 'dir',
        hasChildren: true,
        createdAt: '',
        updatedAt: '',
      },
      {
        id: 40,
        parentId: 1,
        name: 'readme.md',
        kind: 'file',
        hasChildren: false,
        createdAt: '',
        updatedAt: '',
      },
    ],
  })
})

/* ---------------- 测试 ---------------- */

describe('通用移动对话框 —— 目标目录选择器', () => {
  it('不再用写死的 <select>（旧实现只有一个「根目录」选项）', async () => {
    const w = mountDialog()
    await flush()

    // ⚠️ 旧实现是原生 <select>，只有根目录一项
    expect(document.querySelector('select#drive-move-target')).toBeNull()

    // 新实现是 el-tree-select
    expect(document.querySelector('.el-tree-select__popper')).not.toBeNull()
    w.unmount()
  })

  it('对话框标题是「移动节点」，语义是通用移动', async () => {
    const w = mountDialog()
    await flush()
    expect(document.querySelector('.el-dialog')?.textContent).toContain('移动节点')
    w.unmount()
  })

  it('默认目标是根目录，且显示的是「根目录」而不是裸 ID', async () => {
    const w = mountDialog()
    await flush()

    // ⚠️ 根目录必须在树里 —— 否则输入框显示裸的 `1`
    const shown = document.querySelector('.el-select__placeholder')?.textContent ?? ''
    expect(shown).toBe('根目录')
    w.unmount()
  })

  it('展开时会懒加载目录列表，且**只列目录不列文件**', async () => {
    const w = mountDialog()
    await flush()

    await openTargetDropdown()

    expect(mockGetAdminTree).toHaveBeenCalledWith(1)

    // 文件（readme.md）不能作为移动目标 —— 契约 §1.7 要求目标是目录
    const treeText = document.querySelector('.el-tree')?.textContent ?? ''
    expect(treeText).toContain('private-stuff')
    expect(treeText).not.toContain('readme.md')
    w.unmount()
  })

  it('选中一个非根目录后，提交的是那个目录的 ID（不再是写死的 1）', async () => {
    const w = mountDialog()
    await flush()

    await openTargetDropdown()

    // 点树里的「private-stuff」节点
    const treeNodes = Array.from(document.querySelectorAll('.el-tree-node__content'))
    const target = treeNodes.find((n) => (n.textContent ?? '').includes('private-stuff'))
    expect(target).toBeDefined()
    target!.dispatchEvent(new MouseEvent('click', { bubbles: true }))
    await flush()

    // 点「确定」
    const confirm = dialogButton('确定')
    expect(confirm).not.toBeNull()
    confirm!.click()
    await flush()

    const submit = w.emitted('submit')
    expect(submit).toBeTruthy()
    // ⚠️ 旧实现这里永远是 1（根目录）
    expect((submit![0] as [number])[0]).toBe(30)
    w.unmount()
  })

  it('没有加载任何目录时，默认目标是根目录（唯一必然合法的目标）', async () => {
    const w = mountDialog()
    await flush()

    const confirm = dialogButton('确定')
    confirm!.click()
    await flush()

    const submit = w.emitted('submit')
    expect(submit).toBeTruthy()
    expect((submit![0] as [number])[0]).toBe(1)
    w.unmount()
  })

  it('提示里说清「一步移到公开目录」要走列表里的独立按钮', async () => {
    const w = mountDialog()
    await flush()
    expect(document.querySelector('.el-dialog')?.textContent).toContain('移到公开目录')
    w.unmount()
  })

  it('目录加载失败时 resolve 被调用（不会永远转圈），并给出错误提示', async () => {
    mockGetAdminTree.mockRejectedValue(new Error('boom'))
    const w = mountDialog()
    await flush()

    await openTargetDropdown()

    expect(document.querySelector('.el-dialog')?.textContent).toContain('目录列表加载失败')
    w.unmount()
  })
})
