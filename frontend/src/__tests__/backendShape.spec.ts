import { describe, it, expect } from 'vitest'
import { toCamelCaseKeys } from '@/utils/case'

/**
 * 后端响应形状 —— 契约测试
 *
 * ## 为什么这个测试存在
 *
 * 前端类型是手写的，后端是 Rust 写的，两边各写一遍就可能对不上。
 * 键名转换（snake_case → camelCase）又是另一层可能出错的地方。
 *
 * ⚠️ 这里直接用**后端真实的返回形状**作为输入，
 *    断言转换后的结果 —— 类型声明错了、转换漏了字段，都会红。
 *
 * 来源：审计阶段从后端 handler / payload 结构体逐字抄出来的。
 */

/** 后端 `TreeNodePayload` / `AdminTreeNodePayload` —— 只有这四个字段 */
const backendTreeNode = {
  id: 1,
  parent_id: null,
  name: '根目录',
  kind: 'dir',
}

/** 后端树的 items —— 带 has_children 与时间戳 */
const backendTreeItem = {
  id: 2,
  parent_id: 1,
  name: 'media',
  kind: 'dir',
  has_children: true,
  created_at: '2026-01-01T00:00:00Z',
  updated_at: '2026-01-01T00:00:00Z',
}

/** 后端后台节点详情 —— 扁平的，没有 node 包装层 */
const backendNodeDetail = {
  id: 2,
  parent_id: 1,
  name: 'media',
  kind: 'dir',
  path: 'media',
  size: 0,
  mime: null,
  permission: 'public',
  effective_permission: 'public',
  permission_source: 'self',
  permission_source_node_id: 2,
  permission_source_node_name: 'media',
  permission_source_path: 'media',
  blocked_by_node_id: null,
  blocked_by_node_name: null,
  blocked_by_node_path: null,
  sort_order: 0,
  created_at: '2026-01-01T00:00:00Z',
  updated_at: '2026-01-01T00:00:00Z',
  ancestors: [{ id: 1, name: '根目录', path: '' }],
  download_url: null,
  content_url: null,
}

describe('后端响应形状 —— 键名转换', () => {
  it('树的 node 只有四个字段 —— 没有 has_children', () => {
    const camel = toCamelCaseKeys<typeof backendTreeNode>(backendTreeNode)

    // ⚠️ 树的 node 是「被展开的那个节点」，
    //    它**不带** has_children —— 访客侧的空态判定靠的是
    //    children 接口的 node.has_children（真实口径），不是这里。
    expect(camel).not.toHaveProperty('hasChildren')
    expect(camel).toHaveProperty('parentId')
    expect(camel).toHaveProperty('name')
    expect(camel).toHaveProperty('kind')
  })

  it('树的 items 带 has_children —— 转换后为 hasChildren', () => {
    const camel = toCamelCaseKeys<Record<string, unknown>[]>([backendTreeItem])

    expect(camel[0]).toHaveProperty('hasChildren', true)
    expect(camel[0]).toHaveProperty('createdAt', '2026-01-01T00:00:00Z')
    expect(camel[0]).toHaveProperty('updatedAt', '2026-01-01T00:00:00Z')
  })

  it('后台节点详情是扁平的 —— 没有 node 包装层', () => {
    const camel = toCamelCaseKeys<Record<string, unknown>>(backendNodeDetail)

    expect(camel).toHaveProperty('effectivePermission')
    expect(camel).toHaveProperty('permissionSourcePath')
    expect(camel).toHaveProperty('blockedByNodeId')
    expect(camel).toHaveProperty('downloadUrl')
    // ⚠️ 详情是节点本身，不是 { node: {...} } 的包装
    expect(camel).not.toHaveProperty('node')
  })
})
