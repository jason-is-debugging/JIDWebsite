import { ref } from 'vue'
import { uploadDriveFile } from '@/api/driveAdmin'
import { ApiError } from '@/types/common'
import type { DriveNodeAdmin } from '@/types/drive'

/**
 * 上传进度 —— 阶段二
 *
 * ⚠️ **契约限定单文件**（一次只接受一个 `file` 字段）。
 *    多文件是前端编排的 N 次单文件请求，不是一个多文件请求。
 *
 * ⚠️ **默认串行** —— 一次一个文件，符合契约语义，进度条也不会互相盖。
 *
 * ⚠️ 上传失败文案里**主动说「未留下半截文件」**（契约 §1.5 边界 2），
 *    管理员才敢重试。
 */

/** 单个上传任务 */
export interface UploadTask {
  /** 本地唯一 key —— 文件名可能重复，所以加序号 */
  key: string
  fileName: string
  fileSize: number
  /** 已上传字节 */
  loaded: number
  /** 0~1。total 未知时为 -1，表示不确定进度 */
  percent: number
  status: 'pending' | 'uploading' | 'success' | 'failed'
  errorMessage: string | null
  /** 成功后的节点 —— 页面层据此刷新列表 */
  node: DriveNodeAdmin | null
}

/** 契约 §1.5：单文件最大 100 MB */
const MAX_SIZE_MB = 100

/** 错误码 → 用户可读文案 */
export function describeUploadError(err: unknown): string {
  if (!(err instanceof ApiError)) {
    return '网络中断，本次上传未完成，可以重试。'
  }
  switch (err.code) {
    case 50002:
      return '同级目录下已存在同名文件。换个名字，或先删除已有文件。'
    case 50007:
      return '不允许上传该类型的文件，本站禁止上传可执行与脚本类文件。'
    case 10005:
      return `文件大小不能超过 ${MAX_SIZE_MB} MB。`
    case 10001:
      return '请先选择要上传的文件。'
    case 60003:
      return '服务器内部错误，请稍后再试。本次上传未留下半截文件，可以重试。'
    default:
      return `${err.message}。本次上传未留下半截文件，可以重试。`
  }
}

/**
 * 上传队列
 *
 * 只放「一次上传批次」的状态 —— 生命周期与对话框绑定，
 * 对话框关闭就该清掉，不进 store。
 */
export function useDriveUpload() {
  /** 当前批次的任务 */
  const tasks = ref<UploadTask[]>([])

  /** 是否正在上传 */
  const uploading = ref(false)

  /** 清空批次 */
  function reset(): void {
    tasks.value = []
    uploading.value = false
  }

  /**
   * 串行上传一批文件
   *
   * @param files 待上传文件
   * @param targetDirId 目标目录 ID
   * @param onSuccess 每个文件成功后的回调 —— 页面层刷新列表
   */
  async function start(
    files: File[],
    targetDirId: number,
    onSuccess?: (node: DriveNodeAdmin) => void,
  ): Promise<void> {
    if (files.length === 0) return

    uploading.value = true
    tasks.value = files.map((file, index) => ({
      key: `${index}-${file.name}`,
      fileName: file.name,
      fileSize: file.size,
      loaded: 0,
      percent: 0,
      status: 'pending' as const,
      errorMessage: null,
      node: null,
    }))

    for (let i = 0; i < files.length; i += 1) {
      const task = tasks.value[i]
      const file = files[i]
      if (!task || !file) continue

      task.status = 'uploading'
      try {
        const node = await uploadDriveFile(targetDirId, file, (loaded, total) => {
          task.loaded = loaded
          // total 未知（浏览器没给 Content-Length）→ percent = -1
          task.percent = total > 0 ? Math.min(100, Math.round((loaded / total) * 100)) : -1
        })
        task.status = 'success'
        task.percent = 100
        task.loaded = file.size
        task.node = node
        onSuccess?.(node)
      } catch (err) {
        task.status = 'failed'
        task.errorMessage = describeUploadError(err)
      }
    }

    uploading.value = false
  }

  return { tasks, uploading, start, reset }
}
