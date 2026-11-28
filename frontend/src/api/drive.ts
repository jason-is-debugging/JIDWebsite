import { http } from '@/api/client'
import type {
  DriveAncestor,
  DriveChildrenResponse,
  DriveTreeResponse,
  PublicDriveNode,
  PublicDriveNodeDetail,
} from '@/types/drive'

/**
 * 访客侧网盘接口 —— 契约 §四
 *
 * 公开可访问，服务端按访客视角剪枝。
 * 与 `api/driveAdmin.ts` 分开：读代码时能一眼看出哪些接口要鉴权、
 * 哪些响应类型不含权限字段（混在一个文件里容易顺手用错类型）。
 */

/**
 * GET /api/drive/tree —— 访客目录树（懒加载，单层）
 *
 * @param parentId 要展开的目录 ID。省略 = 根节点
 */
export async function getPublicTree(parentId?: number): Promise<DriveTreeResponse> {
  return http.get<never, DriveTreeResponse>('/drive/tree', {
    params: parentId === undefined ? undefined : { parent_id: parentId },
  })
}

/**
 * GET /api/drive/nodes/{id}/children —— 访客目录内容列表
 *
 * ⚠️ 节点不存在 / 对访客不可见 → 404 + code 30002。
 *    前端必须显示「文件不存在」，**不能**显示「权限不足」（泄露存在性）。
 */
export async function getPublicChildren(
  id: number,
): Promise<DriveChildrenResponse<PublicDriveNode>> {
  return http.get<never, DriveChildrenResponse<PublicDriveNode>>(`/drive/nodes/${id}/children`)
}

/**
 * GET /api/drive/nodes/{id} —— 访客节点详情（契约 §4.5）
 *
 * **唯一的 ancestors 来源**。深链进访客网盘时树是懒加载的、
 * 没有完整的根到当前节点的链，所以面包屑不能靠树缓存向上拼。
 */
export async function getPublicNode(id: number): Promise<PublicDriveNodeDetail> {
  return http.get<never, PublicDriveNodeDetail>(`/drive/nodes/${id}`)
}

/**
 * GET /api/drive/files/{id}/download —— 访客文件下载（流式）
 *
 * ⚠️ **不走 axios**。后端返回的是二进制流，走 axios 会把 100MB 文件读进内存 ——
 *    违反项目规则「上传下载必须流式处理，禁止整个文件读入内存」。
 *
 *    正确用法：用原生 `<a href>` 触发浏览器下载，浏览器自己流式落盘。
 *
 * ⚠️ 本函数**有意不提供 blob 下载封装** —— 一旦提供了，
 *    开发就会顺手用它把大文件读进内存。
 */
export function buildDownloadUrl(id: number): string {
  return `/api/drive/files/${id}/download`
}

/**
 * GET /api/drive/files/{id}/content —— 访客文件内联预览（流式）
 *
 * ⚠️ 同 buildDownloadUrl，不走 axios。作为 `<img src>` / `<video src>` 的地址即可。
 */
export function buildContentUrl(id: number): string {
  return `/api/drive/files/${id}/content`
}

/** API 根地址 —— 与 api/client.ts 的 baseURL 保持同源 */
function apiRoot(): string {
  const base = import.meta.env.VITE_API_BASE_URL ?? '/api'
  return base.endsWith('/') ? base.slice(0, -1) : base
}

/**
 * ⚠️ 绝对站内路径 → 完整 URL
 *
 * 后端返回的 download_url / content_url **已含 `/api` 前缀**
 * （形如 `/api/drive/files/12/download`），
 * 拼 baseURL 会变成 `/api/api/drive/files/12/download` → 404。
 * 这与阶段一的 logo_url 是同一个坑。
 *
 * ⚠️ **默认（同源）部署下直接原样返回** —— 阶段一的 `logoUrl` 就是这么用的
 * （`FrontNav.vue` 直接把它当 `<img src>`）。同源时 `/api/...` 就是完整路径。
 *
 * 只有当 API 部署在**另一个 origin** 时才需要补全 —— 那种情况下
 * VITE_API_BASE_URL 是完整的 `https://api.example.com/api`，此时才拼。
 */
export function resolveApiPath(absolutePath: string): string {
  // 已是绝对 URL，直接返回
  if (/^https?:\/\//i.test(absolutePath)) return absolutePath
  // 站内相对路径 —— 原样返回，不要拼 baseURL
  if (absolutePath.startsWith('/')) return absolutePath

  const root = apiRoot()
  return root.endsWith('/') ? root + absolutePath : `${root}/${absolutePath}`
}

/**
 * 访客侧祖先链 → 面包屑条目
 *
 * 契约 §4.5：ancestors 从根到直接父节点，**不含自身**。
 */
export function toAncestorItems(ancestors: DriveAncestor[]): DriveAncestor[] {
  return ancestors
}
