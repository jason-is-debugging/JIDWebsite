import { defineStore } from 'pinia'
import { ref } from 'vue'
import type { DriveTreeNode } from '@/types/drive'

/**
 * 后台网盘树数据 store
 *
 * **只放「后台完整树」这一个状态**，别的都不放。
 * 选中的节点、当前目录、权限面板状态都在页面局部。
 *
 * 为什么它值得进 store：树数据有**两个独立的消费者**——
 * 左侧树组件（渲染导航）与删除统计（契约 B-34 决策 D，前端从已加载的树自己算）。
 * 访客侧的面包屑也能用树缓存拼，但 props 链短；
 * 后台的删除统计在另一个子树（对话框）里，中间隔着表格，props 链有 3~4 层。
 */
export const useDriveAdminStore = defineStore('driveAdmin', () => {
  /**
   * 已加载的节点：id → 节点
   *
   * 扁平 Map 而非嵌套树 —— 删除统计要递归遍历，扁平更好走。
   * 写入时**批量写完整体替换一次**，规避 reactive Map 的部分追踪风险。
   */
  const nodes = ref<Map<number, DriveTreeNode>>(new Map())

  /** 每个节点已加载的子节点 ID 列表（用于判断子树是否完整） */
  const loadedChildren = ref<Map<number, number[]>>(new Map())

  /** 已加载子树且确认没有更多子节点的节点 ID（剪枝后为空也算加载完） */
  const fullyLoaded = ref<Set<number>>(new Set())

  /** 写入一批节点 */
  function putNodes(list: DriveTreeNode[]): void {
    const next = new Map(nodes.value)
    for (const node of list) next.set(node.id, node)
    nodes.value = next
  }

  /** 记录某节点的子节点已加载完成 */
  function markLoaded(parentId: number, childIds: number[]): void {
    const nextChildren = new Map(loadedChildren.value)
    nextChildren.set(parentId, childIds)
    loadedChildren.value = nextChildren

    const nextLoaded = new Set(fullyLoaded.value)
    nextLoaded.add(parentId)
    fullyLoaded.value = nextLoaded
  }

  /** 节点是否已从后端完整加载（用于删除前的「确保子树已加载」） */
  function isFullyLoaded(id: number): boolean {
    return fullyLoaded.value.has(id)
  }

  /** 某节点的子节点 ID 列表 */
  function childIdsOf(id: number): number[] {
    return loadedChildren.value.get(id) ?? []
  }

  /** 取节点 */
  function nodeOf(id: number): DriveTreeNode | undefined {
    return nodes.value.get(id)
  }

  /** 移除一个节点及其整棵子树（删除成功后调用） */
  function removeSubtree(id: number): void {
    const next = new Map(nodes.value)
    const nextChildren = new Map(loadedChildren.value)
    const nextLoaded = new Set(fullyLoaded.value)

    const stack = [id]
    while (stack.length > 0) {
      const cur = stack.pop()
      if (cur === undefined) continue
      next.delete(cur)
      nextLoaded.delete(cur)
      const kids = nextChildren.get(cur)
      nextChildren.delete(cur)
      if (kids) stack.push(...kids)
    }

    nodes.value = next
    loadedChildren.value = nextChildren
    fullyLoaded.value = nextLoaded
  }

  /** 清空（退出管理页或登出时） */
  function reset(): void {
    nodes.value = new Map()
    loadedChildren.value = new Map()
    fullyLoaded.value = new Set()
  }

  return {
    nodes,
    loadedChildren,
    fullyLoaded,
    putNodes,
    markLoaded,
    isFullyLoaded,
    childIdsOf,
    nodeOf,
    removeSubtree,
    reset,
  }
})
