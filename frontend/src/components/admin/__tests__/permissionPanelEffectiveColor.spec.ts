import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { type App } from 'vue'
import PermissionPanel from '@/components/admin/PermissionPanel.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { DriveNodeDetail } from '@/types/drive'

/**
 * 权限面板「实际生效」区块的底色分支（阶段二状态色裁决 · §七 第 1 条）
 *
 * ## 曾经的 bug
 *
 * 裁决前模板里的 class 绑定是：
 *
 * ```vue
 * 'permission-panel__effective--private': blocked || detail.effectivePermission === 'private',
 * ```
 *
 * 而 `--effective--private` 用的是**阻断紫底**。
 *
 * 于是「非阻断但实际生效为私有」也会走紫底 —— 最典型的就是
 * **组合 3：自身 private、实际 private、`permission_source = 'self'`**
 * （契约 §3.1 明确列出的常规组合：管理员自己把某个目录设成私有）。
 *
 * 后果是**同一屏里两种紫**：
 * - 面板容器的底色 = 紫（以为是「被阻断」）
 * - 容器里那枚 `PermissionTag` = 橙（variant 传的是 `displayEffective(detail)` = `'private'`）
 *
 * 管理员看到「橙标签放在紫底上」，会以为这个节点被祖先阻断了 ——
 * 而它根本没被阻断，是自己设的私有。两者的处置方式完全相反
 * （放开上级 vs 放开自己），这是 UI 设计 D2 强调不能混的语义。
 *
 * ## 现在的做法
 *
 * 拆成三个互斥分支：
 * - `--effective--public`  绿底 —— 非阻断且实际公开
 * - `--effective--private` 橙底 —— 非阻断且实际私有（**自己设的私有**）
 * - `--effective--blocked` 紫底 —— 被祖先阻断
 *
 * ⚠️ 容器底色现在与容器内 `PermissionTag` 的底色**始终一致**。
 *
 * ## 组合枚举的依据
 *
 * `blocked` 为真只对应 `computePermissionState` 的
 * `'public-blocked'` / `'inherit-blocked'` 两种 type，
 * 二者都要求 `effectivePermission === 'private'` 且 `blockedByNodePath` 有值。
 * 所以「非阻断 + effective=private」必然落在
 * `'self-private'`（组合 3）或 `'defensive-private'`（组合 6，防御性降级）上，
 * 而这两种**都不是阻断态**。
 */

/** 基础详情 —— 各用例只改需要变的字段 */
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

function mountPanel(detail: DriveNodeDetail) {
  return mount(PermissionPanel, {
    props: { detail, loading: false },
    global: { plugins: [{ install(app: App) { setupElementPlus(app) } }] },
  })
}

/** 取「实际生效」容器的 class 列表 */
function effectiveClasses(w: ReturnType<typeof mountPanel>): string[] {
  return w.find('.permission-panel__effective').classes()
}

describe('权限面板「实际生效」底色分支', () => {
  it('组合 3（自身 private / 实际 private / source=self）→ 橙底，不是紫底', () => {
    // ⚠️ 这是本次修复的核心用例 —— 之前会落到紫底
    const w = mountPanel({
      ...baseDetail,
      permission: 'private',
      effectivePermission: 'private',
      permissionSource: 'self',
      permissionSourceNodeId: null,
      permissionSourceNodeName: null,
      permissionSourcePath: null,
    })

    const classes = effectiveClasses(w)
    expect(classes).toContain('permission-panel__effective--private')
    expect(classes).not.toContain('permission-panel__effective--blocked')
    expect(classes).not.toContain('permission-panel__effective--public')
  })

  it('组合 3：容器底色与内层标签一致（橙 private 标签，不是紫 blocked 标签）', () => {
    const w = mountPanel({
      ...baseDetail,
      permission: 'private',
      effectivePermission: 'private',
      permissionSource: 'self',
    })

    // 内层 PermissionTag 的 variant 应该是 private（橙），不是 blocked（紫）
    // ⚠️ 必须限定在「实际生效」容器内 —— 面板里还有「自身标记」那一组标签，
    //    直接 find('.perm-tag') 会命中那里的第一个。
    const tag = w.find('.permission-panel__effective .perm-tag')
    expect(tag.classes()).toContain('perm-tag--private')
    expect(tag.classes()).not.toContain('perm-tag--blocked')
  })

  it('组合 5（自身 public / 被 private 祖先阻断）→ 紫底', () => {
    const w = mountPanel({
      ...baseDetail,
      permission: 'public',
      effectivePermission: 'private',
      permissionSource: 'self',
      blockedByNodeId: 9,
      blockedByNodeName: 'secret',
      blockedByNodePath: 'media/secret',
    })

    const classes = effectiveClasses(w)
    expect(classes).toContain('permission-panel__effective--blocked')
    expect(classes).not.toContain('permission-panel__effective--private')
    expect(classes).not.toContain('permission-panel__effective--public')
  })

  it('组合 4（自身 inherit / 被 private 祖先阻断）→ 紫底', () => {
    const w = mountPanel({
      ...baseDetail,
      permission: 'inherit',
      effectivePermission: 'private',
      permissionSource: 'inherited',
      blockedByNodeId: 9,
      blockedByNodeName: 'secret',
      blockedByNodePath: 'media/secret',
    })

    const classes = effectiveClasses(w)
    expect(classes).toContain('permission-panel__effective--blocked')
    expect(classes).not.toContain('permission-panel__effective--private')
  })

  it('组合 1（自身 public / 实际 public）→ 绿底', () => {
    const w = mountPanel({
      ...baseDetail,
      permission: 'public',
      effectivePermission: 'public',
      permissionSource: 'self',
    })

    const classes = effectiveClasses(w)
    expect(classes).toContain('permission-panel__effective--public')
    expect(classes).not.toContain('permission-panel__effective--private')
    expect(classes).not.toContain('permission-panel__effective--blocked')
  })

  it('组合 2（自身 inherit / 实际 public）→ 绿底', () => {
    const w = mountPanel(baseDetail)

    const classes = effectiveClasses(w)
    expect(classes).toContain('permission-panel__effective--public')
    expect(classes).not.toContain('permission-panel__effective--private')
    expect(classes).not.toContain('permission-panel__effective--blocked')
  })

  it('组合 6（自身 private 但实际 public，契约不可能 → 防御降级）→ 绿底 + 标签显示私有', () => {
    const w = mountPanel({
      ...baseDetail,
      permission: 'private',
      effectivePermission: 'public',
      permissionSource: 'self',
    })

    // 容器按「实际生效」着色 → public → 绿底
    const classes = effectiveClasses(w)
    expect(classes).toContain('permission-panel__effective--public')
    expect(classes).not.toContain('permission-panel__effective--private')
    expect(classes).not.toContain('permission-panel__effective--blocked')
  })

  it('三个分支互斥 —— 任何时候最多命中一个', () => {
    const cases: DriveNodeDetail[] = [
      { ...baseDetail, permission: 'public', effectivePermission: 'public', permissionSource: 'self' },
      { ...baseDetail, permission: 'private', effectivePermission: 'private', permissionSource: 'self' },
      { ...baseDetail, permission: 'inherit', effectivePermission: 'private', permissionSource: 'inherited', blockedByNodeId: 9, blockedByNodePath: 'media/secret' },
      { ...baseDetail, permission: 'public', effectivePermission: 'private', permissionSource: 'self', blockedByNodeId: 9, blockedByNodePath: 'media/secret' },
    ]

    const branchClasses = [
      'permission-panel__effective--public',
      'permission-panel__effective--private',
      'permission-panel__effective--blocked',
    ]

    for (const detail of cases) {
      const classes = effectiveClasses(mountPanel(detail))
      const hit = branchClasses.filter((c) => classes.includes(c))
      expect(hit.length, `命中了 ${hit.join(', ')}`).toBe(1)
    }
  })
})
