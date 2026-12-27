import { http } from '@/api/client'
import type {
  BatchSetPermissionRequest,
  BatchSetPermissionResponse,
  CreateDriveFolderRequest,
  DeleteDriveNodeResponse,
  DriveChildrenResponse,
  DriveNodeAdmin,
  DriveNodeDetail,
  DriveTreeResponse,
  MoveDriveNodeRequest,
  RenameDriveNodeRequest,
  SetDrivePermissionRequest,
} from '@/types/drive'

/**
 * 后台侧网盘接口 —— 契约《阶段二-云盘后台接口契约》§一
 *
 * 全部需要管理员身份。响应类型带完整权限字段，
 * 与访客侧的 `PublicDriveNode` 是两个独立类型。
 */

/** GET /api/admin/drive/tree —— 后台完整树（不剪枝，不带权限字段） */
export async function getAdminTree(parentId?: number): Promise<DriveTreeResponse> {
  return http.get<never, DriveTreeResponse>('/admin/drive/tree', {
    params: parentId === undefined ? undefined : { parent_id: parentId },
  })
}

/** GET /api/admin/drive/nodes/{id} —— 节点详情（含权限、祖先链、URL） */
export async function getAdminNode(id: number): Promise<DriveNodeDetail> {
  return http.get<never, DriveNodeDetail>(`/admin/drive/nodes/${id}`)
}

/** GET /api/admin/drive/nodes/{id}/children —— 后台目录内容列表（含权限信息） */
export async function getAdminChildren(
  id: number,
): Promise<DriveChildrenResponse<DriveNodeAdmin>> {
  return http.get<never, DriveChildrenResponse<DriveNodeAdmin>>(
    `/admin/drive/nodes/${id}/children`,
  )
}

/** POST /api/admin/drive/nodes —— 新建文件夹 */
export async function createDriveFolder(req: CreateDriveFolderRequest): Promise<DriveNodeAdmin> {
  return http.post<never, DriveNodeAdmin>('/admin/drive/nodes', req)
}

/**
 * POST /api/admin/drive/nodes/{id}/upload —— 文件上传（流式落盘）
 *
 * ⚠️ 单文件。契约限定一次只接受一个 `file` 字段 —— 多文件是前端编排的 N 次单文件请求。
 * ⚠️ 不手动设置 Content-Type —— 让浏览器自动带 multipart/form-data; boundary=...，
 *    手动设了反而会因缺 boundary 导致后端解析失败。
 *
 * @param id 目标目录的节点 ID，必须是存在的目录
 * @param file 待上传文件
 * @param onProgress 上传进度回调。浏览器不支持时 total 可能为 0
 */
export async function uploadDriveFile(
  id: number,
  file: File,
  onProgress?: (loaded: number, total: number) => void,
): Promise<DriveNodeAdmin> {
  const form = new FormData()
  form.append('file', file)
  return http.post<never, DriveNodeAdmin>(`/admin/drive/nodes/${id}/upload`, form, {
    onUploadProgress: (event) => {
      if (!onProgress) return
      // ⚠️ 浏览器没给 Content-Length 时 total 是 undefined —— 传 0 表示"总量未知"，
      //    前端据此显示不确定态进度条（而不是永远 0%）
      onProgress(event.loaded, event.total ?? 0)
    },
  })
}

/** PUT /api/admin/drive/nodes/{id} —— 重命名 */
export async function renameDriveNode(
  id: number,
  req: RenameDriveNodeRequest,
): Promise<DriveNodeAdmin> {
  return http.put<never, DriveNodeAdmin>(`/admin/drive/nodes/${id}`, req)
}

/** PUT /api/admin/drive/nodes/{id}/location —— 移动 */
export async function moveDriveNode(
  id: number,
  req: MoveDriveNodeRequest,
): Promise<DriveNodeAdmin> {
  return http.put<never, DriveNodeAdmin>(`/admin/drive/nodes/${id}/location`, req)
}

/**
 * DELETE /api/admin/drive/nodes/{id} —— 删除（递归）
 *
 * ⚠️ 请求体不带 confirmed 标志（契约 B-30：只由前端弹确认框，后端不强制）。
 * ⚠️ force 参数保留但阶段二无实际作用 —— **不传**。
 */
export async function deleteDriveNode(
  id: number,
  force = false,
): Promise<DeleteDriveNodeResponse> {
  return http.delete<never, DeleteDriveNodeResponse>(`/admin/drive/nodes/${id}`, {
    params: force ? { force: 'true' } : undefined,
  })
}

/**
 * PUT /api/admin/drive/nodes/{id}/permission —— 设置单节点权限
 *
 * ⚠️ 响应返回该节点**重新计算后**的完整结构（新的 effectivePermission）。
 *    前端必须同时刷新内容列表与树 —— 因为子孙的生效权限也变了。
 */
export async function setDrivePermission(
  id: number,
  req: SetDrivePermissionRequest,
): Promise<DriveNodeAdmin> {
  return http.put<never, DriveNodeAdmin>(`/admin/drive/nodes/${id}/permission`, req)
}

/**
 * PUT /api/admin/drive/nodes/permissions —— 批量设置权限
 *
 * ⚠️ 原子性：任一节点不存在 → 整个请求失败，不改任何节点。
 * ⚠️ nodeIds 含根节点 → 50005，整个请求失败。
 */
export async function batchSetPermission(
  req: BatchSetPermissionRequest,
): Promise<BatchSetPermissionResponse> {
  return http.put<never, BatchSetPermissionResponse>('/admin/drive/nodes/permissions', req)
}
