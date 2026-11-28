import { describe, it, expect } from 'vitest'
import { toCamelCaseKeys } from '@/utils/case'

/**
 * 响应方向 snake_case → camelCase。
 *
 * 树节点的关键字段是 has_children → hasChildren：
 * el-tree 的 isLeaf 映射函数读的就是这个 camelCase 键。
 * 如果转换漏了它，目录会被当成叶子，树永远展不开。
 */
describe('响应体 snake_case → camelCase', () => {
  it('has_children 转成 hasChildren', () => {
    const body = toCamelCaseKeys({
      id: 2,
      name: 'media',
      kind: 'dir',
      has_children: true,
    })
    expect(body).toEqual({ id: 2, name: 'media', kind: 'dir', hasChildren: true })
  })

  it('嵌套的 items 数组也要转', () => {
    const body = toCamelCaseKeys({
      node: { id: 1, parent_id: null },
      items: [{ id: 2, parent_id: 1, has_children: true }],
    })
    expect(body).toEqual({
      node: { id: 1, parentId: null },
      items: [{ id: 2, parentId: 1, hasChildren: true }],
    })
  })
})
