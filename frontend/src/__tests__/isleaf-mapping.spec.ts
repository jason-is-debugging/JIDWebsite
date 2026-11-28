import { describe, it, expect } from 'vitest'
import Node from 'element-plus/es/components/tree/src/model/node.mjs'

/**
 * 这个测试锁定一个真实踩过的坑：
 *
 * el-tree 的 `isLeaf` 语义是「**是**叶子节点」，
 * 而契约的 `has_children` 语义是「**有**子节点」—— 两者方向相反。
 *
 * Element Plus 在 lazy 模式下把用户给的 isLeaf **直接赋值**给节点状态
 * （源码 node.mjs 的 updateLeafState：`this.isLeaf = this.isLeafByUser`），
 * 不会帮你取反。
 *
 * 所以写成 `isLeaf: 'hasChildren'` 会让**所有目录都被当成叶子、永远展不开**。
 *
 * 这个测试用真实的 Element Plus Node 类验证该行为，
 * 防止后来者"优化"回直接映射。
 */
function makeNode(isLeafProp: unknown): { isLeaf?: boolean } {
  const node = new Node({ data: {}, store: {} as never })
  const store = {
    lazy: true,
    props: { isLeaf: isLeafProp },
    registerNode: () => {},
    _initDefaultCheckedNode: () => {},
  }
  ;(node as unknown as { store: unknown }).store = store
  ;(node as unknown as { data: unknown }).data = { id: 1, label: 'x', hasChildren: true }
  ;(node as unknown as { level: number }).level = 1
  ;(node as unknown as { initialize: () => void }).initialize()
  return node
}

describe('Element Plus 树的 isLeaf 映射方向', () => {
  it('直接映射 hasChildren 是错的：目录会被当成叶子', () => {
    const node = makeNode('hasChildren')
    // hasChildren=true（目录有子节点），但 isLeaf 被赋值为 true → 永远展不开
    expect(node.isLeaf).toBe(true)
  })

  it('取反映射才对：有子节点的目录不是叶子', () => {
    const node = makeNode((d: { hasChildren?: boolean }) => d.hasChildren !== true)
    expect(node.isLeaf).toBe(false)
  })

  it('无子节点的节点在取反映射下是叶子', () => {
    const node = new Node({ data: {}, store: {} as never })
    const store = {
      lazy: true,
      props: { isLeaf: (d: { hasChildren?: boolean }) => d.hasChildren !== true },
      registerNode: () => {},
      _initDefaultCheckedNode: () => {},
    }
    ;(node as unknown as { store: unknown }).store = store
    ;(node as unknown as { data: unknown }).data = { id: 2, label: 'f.txt', hasChildren: false }
    ;(node as unknown as { level: number }).level = 1
    ;(node as unknown as { initialize: () => void }).initialize()
    expect(node.isLeaf).toBe(true)
  })
})
