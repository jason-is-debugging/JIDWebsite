import { describe, it, expect } from 'vitest'
import { computeDeleteStats } from '@/utils/driveTree'
import type { DriveTreeNode } from '@/types/drive'

/**
 * 删除统计的 `complete` 标志。
 *
 * ## 为什么这个测试存在
 *
 * `walk()` 递归时对每个节点都查 `isFullyLoaded(id)`，
 * 子树没加载完就把 `complete` 置 false。
 *
 * ⚠️ 但**文件节点永远不会"被加载"** —— `markLoaded(parentId, childIds)`
 * 标记的是父节点，文件自己从来不是任何人的 parent。
 * 所以 `isFullyLoaded(fileId)` 恒为 false。
 *
 * 结果：**任何含文件的子树都会被判为"统计不完整"**，
 * 删除确认框每次都显示「⚠ 部分内容未能统计，实际删除数量可能更多」——
 * 而实际上文件数已经数对了。
 *
 * 叶子节点（文件）本来就没有子节点，"有没有加载完"对它没有意义。
 */

function dir(id: number, parentId: number | null, name: string, hasChildren: boolean): DriveTreeNode {
  return { id, parentId, name, kind: 'dir', hasChildren, createdAt: '', updatedAt: '' }
}

function file(id: number, parentId: number | null, name: string): DriveTreeNode {
  return { id, parentId, name, kind: 'file', hasChildren: false, createdAt: '', updatedAt: '' }
}

/**
 * 模拟 store：
 * - nodes 是已见过的节点表
 * - children 是「已加载的子节点 ID 列表」
 * - loaded 是「已完整加载的目录 ID 集合」
 */
function makeStore() {
  const nodes = new Map<number, DriveTreeNode>()
  const children = new Map<number, number[]>()
  const loaded = new Set<number>()

  return {
    nodes,
    children,
    loaded,
    put(n: DriveTreeNode) {
      nodes.set(n.id, n)
    },
    markLoaded(parentId: number, childIds: number[]) {
      children.set(parentId, childIds)
      loaded.add(parentId)
    },
    nodeOf: (id: number) => nodes.get(id),
    childIdsOf: (id: number) => children.get(id) ?? [],
    isFullyLoaded: (id: number) => loaded.has(id),
  }
}

describe('删除统计的完整性判定', () => {
  it('子树已加载且含文件时，complete 应为 true', () => {
    const s = makeStore()
    // media(2) → images(3) → a.png(4)
    s.put(dir(2, 1, 'media', true))
    s.put(dir(3, 2, 'images', true))
    s.put(file(4, 3, 'a.png'))
    s.markLoaded(1, [2])
    s.markLoaded(2, [3])
    s.markLoaded(3, [4])

    const stats = computeDeleteStats(2, s.nodeOf, s.childIdsOf, s.isFullyLoaded)

    expect(stats.complete).toBe(true)
    expect(stats.fileCount).toBe(1)
    expect(stats.dirCount).toBe(2)
  })

  it('子树未加载时，complete 应为 false', () => {
    const s = makeStore()
    // media(2) 声明有子节点，但子节点没加载过
    s.put(dir(2, 1, 'media', true))
    s.markLoaded(1, [2])

    const stats = computeDeleteStats(2, s.nodeOf, s.childIdsOf, s.isFullyLoaded)

    expect(stats.complete).toBe(false)
  })

  it('空目录（已加载、无子节点）complete 应为 true', () => {
    const s = makeStore()
    s.put(dir(2, 1, 'empty', false))
    s.markLoaded(1, [2])

    const stats = computeDeleteStats(2, s.nodeOf, s.childIdsOf, s.isFullyLoaded)

    expect(stats.complete).toBe(true)
    expect(stats.dirCount).toBe(1)
    expect(stats.fileCount).toBe(0)
  })

  it('深层目录里多个文件都要数进去', () => {
    const s = makeStore()
    s.put(dir(2, 1, 'media', true))
    s.put(dir(3, 2, 'images', true))
    s.put(file(4, 3, 'a.png'))
    s.put(file(5, 3, 'b.png'))
    s.put(dir(6, 2, 'docs', true))
    s.put(file(7, 6, 'c.md'))
    s.markLoaded(1, [2])
    s.markLoaded(2, [3, 6])
    s.markLoaded(3, [4, 5])
    s.markLoaded(6, [7])

    const stats = computeDeleteStats(2, s.nodeOf, s.childIdsOf, s.isFullyLoaded)

    expect(stats.complete).toBe(true)
    expect(stats.fileCount).toBe(3)
    expect(stats.dirCount).toBe(3)
  })
})
