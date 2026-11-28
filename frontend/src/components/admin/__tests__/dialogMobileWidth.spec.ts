import { describe, expect, it, vi, afterEach } from 'vitest'
import { mount } from '@vue/test-utils'
import { nextTick, type App } from 'vue'
import { useDialogWidth } from '@/composables/useDialogWidth'
import DriveNameDialog from '@/components/admin/DriveNameDialog.vue'
import DriveMoveDialog from '@/components/admin/DriveMoveDialog.vue'
import DriveDeleteDialog from '@/components/admin/DriveDeleteDialog.vue'
import DriveUploadDialog from '@/components/admin/DriveUploadDialog.vue'
import DrivePermissionBatchDialog from '@/components/admin/DrivePermissionBatchDialog.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { DriveNodeAdmin } from '@/types/drive'

/**
 * 移动端弹窗全屏（审计 G2 / UI 设计 §6.2）
 *
 * ## 设计要求
 *
 * UI 设计 §6.2 响应式速查表：「弹窗 | 居中 480/560px | **全屏**」。
 * 480px 的弹窗在 375px 视口下必然溢出，删除确认框的「确认删除」按钮
 * 还会被挤到一屏之外 —— 管理员要么横向拖页面，要么误点不到。
 *
 * ## 为什么测这个
 *
 * 宽度是**算出来的**（移动端 '100%'，桌面端固定 px），不是纯 CSS ——
 * 所以它是可以在 jsdom 里断言的真实行为，不是「测不了布局就写个假测试」。
 *
 * ⚠️ jsdom **没有实现 `matchMedia`** —— `useMediaQuery` 里那句
 *    `if (!window.matchMedia) return` 就是为此兜底的。
 *    所以这里自己 stub 一个可控的 `matchMedia`，让两种断点都能走到。
 */

/** 匹配到的查询串 */
let matchedQuery = ''

/** 当前是否视为移动端 */
let mobile = false

/**
 * stub `window.matchMedia`
 *
 * 只关心「是不是 (max-width: 767px)」这一条 —— 其它查询串一律返回桌面端。
 */
function stubMatchMedia(): void {
  Object.defineProperty(window, 'matchMedia', {
    writable: true,
    configurable: true,
    value: (query: string): MediaQueryList => {
      matchedQuery = query
      const matches = query.includes('max-width: 767px') ? mobile : false
      return {
        matches,
        media: query,
        onchange: null,
        addEventListener: vi.fn(),
        removeEventListener: vi.fn(),
        addListener: vi.fn(),
        removeListener: vi.fn(),
        dispatchEvent: vi.fn(),
      } as unknown as MediaQueryList
    },
  })
}

afterEach(() => {
  mobile = false
  matchedQuery = ''
  // 还原成 jsdom 的原始状态（undefined）
  Object.defineProperty(window, 'matchMedia', {
    writable: true,
    configurable: true,
    value: undefined,
  })
  document.body.innerHTML = ''
})

/** 挂一个只关心宽度的测试宿主 */
function mountWidthProbe(desktopWidth: string) {
  const Probe = {
    setup() {
      const width = useDialogWidth(desktopWidth)
      return { width }
    },
    template: '<div>{{ width }}</div>',
  }
  return mount(Probe)
}

describe('弹窗宽度 composable', () => {
  it('桌面端：保持固定 px 宽度', async () => {
    stubMatchMedia()
    mobile = false

    const w = mountWidthProbe('480px')
    await nextTick()
    expect(w.text()).toBe('480px')
  })

  it('移动端：宽度变成 100%', async () => {
    stubMatchMedia()
    mobile = true

    const w = mountWidthProbe('480px')
    await nextTick()
    expect(w.text()).toBe('100%')
  })

  it('用的是统一的移动端断点（max-width: 767px）', () => {
    stubMatchMedia()
    mobile = true
    mountWidthProbe('560px')
    expect(matchedQuery).toContain('max-width: 767px')
  })

  it('不同桌面宽度的弹窗，移动端一律 100%', async () => {
    stubMatchMedia()
    mobile = true

    for (const desktop of ['480px', '560px']) {
      const w = mountWidthProbe(desktop)
      await nextTick()
      expect(w.text()).toBe('100%')
    }
  })
})

/** 节点样例 —— 删除 / 移动对话框都要一个 node */
const sampleNode: DriveNodeAdmin = {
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
}

/**
 * 挂一个对话框
 *
 * ⚠️ 五个弹窗的 props 各不相同，这里统一按「未知 props」挂载 ——
 *    `Record<string, unknown>` 无法直接传给泛型化的 `mount`，
 *    所以用 `as never` 收窄掉类型检查（运行时行为不受影响）。
 */
function mountDialog(component: unknown, props: Record<string, unknown>) {
  return mount(component as never, {
    props: props as never,
    attachTo: document.body,
    global: { plugins: [{ install(app: App) { setupElementPlus(app) } }] },
  })
}

/**
 * 读出弹窗实际生效的宽度
 *
 * ⚠️ Element Plus 2.x 的 `el-dialog` **不是**直接写 `style.width`，
 *    而是写 CSS 变量 `--el-dialog-width`（由 `el-dialog` 的样式消费）。
 *    所以要读这个变量，读 `style.width` 会拿到空串 —— 那不是「宽度没生效」。
 */
async function readDialogWidth(): Promise<string> {
  await nextTick()
  await new Promise((r) => setTimeout(r, 20))
  await nextTick()

  const dialog = document.querySelector('.el-dialog') as HTMLElement | null
  if (!dialog) return ''
  return dialog.style.getPropertyValue('--el-dialog-width').trim()
}

describe('五个后台弹窗 —— 移动端全屏', () => {
  it('DriveNameDialog：移动端宽度 100%，桌面端 480px', async () => {
    stubMatchMedia()
    mobile = true
    const w = mountDialog(DriveNameDialog, { modelValue: true, mode: 'create' })
    expect(await readDialogWidth()).toBe('100%')
    w.unmount()

    mobile = false
    const w2 = mountDialog(DriveNameDialog, { modelValue: true, mode: 'create' })
    expect(await readDialogWidth()).toBe('480px')
    w2.unmount()
  })

  it('DriveMoveDialog：移动端宽度 100%，桌面端 480px', async () => {
    stubMatchMedia()
    mobile = true
    const w = mountDialog(DriveMoveDialog, { modelValue: true, node: sampleNode })
    expect(await readDialogWidth()).toBe('100%')
    w.unmount()

    mobile = false
    const w2 = mountDialog(DriveMoveDialog, { modelValue: true, node: sampleNode })
    expect(await readDialogWidth()).toBe('480px')
    w2.unmount()
  })

  it('DriveDeleteDialog：移动端宽度 100%，桌面端 480px', async () => {
    stubMatchMedia()
    mobile = true
    const w = mountDialog(DriveDeleteDialog, { modelValue: true, node: sampleNode, stats: null })
    expect(await readDialogWidth()).toBe('100%')
    w.unmount()

    mobile = false
    const w2 = mountDialog(DriveDeleteDialog, { modelValue: true, node: sampleNode, stats: null })
    expect(await readDialogWidth()).toBe('480px')
    w2.unmount()
  })

  it('DriveUploadDialog：移动端宽度 100%，桌面端 560px', async () => {
    stubMatchMedia()
    mobile = true
    const w = mountDialog(DriveUploadDialog, {
      modelValue: true,
      targetDirId: 1,
      targetPath: '',
    })
    expect(await readDialogWidth()).toBe('100%')
    w.unmount()

    mobile = false
    const w2 = mountDialog(DriveUploadDialog, {
      modelValue: true,
      targetDirId: 1,
      targetPath: '',
    })
    expect(await readDialogWidth()).toBe('560px')
    w2.unmount()
  })

  it('DrivePermissionBatchDialog：移动端宽度 100%，桌面端 560px', async () => {
    stubMatchMedia()
    mobile = true
    const w = mountDialog(DrivePermissionBatchDialog, {
      modelValue: true,
      nodes: [sampleNode],
    })
    expect(await readDialogWidth()).toBe('100%')
    w.unmount()

    mobile = false
    const w2 = mountDialog(DrivePermissionBatchDialog, {
      modelValue: true,
      nodes: [sampleNode],
    })
    expect(await readDialogWidth()).toBe('560px')
    w2.unmount()
  })
})

describe('删除确认框 —— 移动端底部操作区', () => {
  it('footer 包了一层容器 —— 移动端按钮才能各自通栏', async () => {
    stubMatchMedia()
    mobile = true

    const w = mountDialog(DriveDeleteDialog, { modelValue: true, node: sampleNode, stats: null })
    await nextTick()
    await new Promise((r) => setTimeout(r, 20))
    await nextTick()

    // 两个按钮都要在 .drive-delete__footer 里（CSS 挂在这个容器上）
    const footer = document.querySelector('.drive-delete__footer')
    expect(footer).not.toBeNull()
    expect(footer?.querySelectorAll('button').length).toBe(2)

    w.unmount()
  })
})
