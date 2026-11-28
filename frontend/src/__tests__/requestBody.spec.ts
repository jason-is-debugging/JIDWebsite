import { describe, it, expect } from 'vitest'
import { toSnakeCaseBody } from '@/utils/case'

/**
 * 锁定一个容易漏的地方：数组元素里的对象也要转。
 *
 * 批量设置权限的请求体是 `{ nodeIds: number[], permission }` ——
 * nodeIds 是数字数组，本身不需要转。但如果将来有
 * `{ items: [{ parentId: 1 }] }` 这种结构，只转顶层就会漏掉。
 */
describe('请求体 camelCase → snake_case', () => {
  it('顶层字段转换', () => {
    const body = toSnakeCaseBody({ parentId: 3, name: 'a' })
    expect(body).toEqual({ parent_id: 3, name: 'a' })
  })

  it('批量权限的 nodeIds 数组保持原样', () => {
    const body = toSnakeCaseBody({ nodeIds: [1, 2, 3], permission: 'private' })
    expect(body).toEqual({ node_ids: [1, 2, 3], permission: 'private' })
  })

  it('数组里的对象也要转', () => {
    const body = toSnakeCaseBody({ items: [{ parentId: 1, nodeId: 2 }] })
    expect(body).toEqual({ items: [{ parent_id: 1, node_id: 2 }] })
  })

  it('嵌套对象也要转', () => {
    const body = toSnakeCaseBody({ outer: { innerKey: { deepKey: 1 } } })
    expect(body).toEqual({ outer: { inner_key: { deep_key: 1 } } })
  })
})
