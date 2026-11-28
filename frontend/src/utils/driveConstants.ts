import { ApiCode, ApiError } from '@/types/common'

/**
 * 网盘共享常量
 *
 * ⚠️ **为什么单独放一个文件**：
 * 「根节点 ID」与「单文件上传上限」这两个常量原先在 6 个组件里各抄一份，
 * 契约 §2.2 把根节点钉死为 1、§1.5 把上传上限钉死为 100 MB ——
 * 它们是**契约事实**，不是组件的私有实现，抄一份就多一个漂移点。
 */

/** 根节点 ID —— 契约 §2.2 固定为 1，恒为公开且不可修改 */
export const DRIVE_ROOT_ID = 1

/** 根目录显示名 */
export const DRIVE_ROOT_NAME = '根目录'

/** 契约 §1.5：单文件最大 100 MB */
export const DRIVE_MAX_UPLOAD_SIZE_MB = 100

/**
 * 上传错误码 → 用户可读文案
 *
 * ⚠️ **失败文案里必须主动说「未留下半截文件」**（契约 §1.5 边界 2）——
 *    管理员才敢点重试。
 *
 * ⚠️ **这里是唯一的实现** —— 原先 `DriveUploadDialog.vue` 与
 *    `composables/useDriveUpload.ts` 各写一份，两份文案还不一样
 *    （一处叫「文件名不合法」，一处叫「不允许上传该类型的文件」）。
 */
export function describeUploadError(err: unknown): string {
  if (!(err instanceof ApiError)) {
    return '上传失败，网络中断，本次上传未完成，可以重试。'
  }
  switch (err.code) {
    case ApiCode.NAME_CONFLICT:
      return '同级目录下已存在同名文件。换个名字，或先删除已有文件。'
    case ApiCode.INVALID_FILE_NAME:
      return '文件名不合法。文件名不能包含路径分隔符或 < > : " | ? * 等字符。'
    case ApiCode.PAYLOAD_TOO_LARGE:
      return `文件大小不能超过 ${DRIVE_MAX_UPLOAD_SIZE_MB} MB。`
    case ApiCode.PARAM_MISSING:
      return '请先选择要上传的文件。'
    case ApiCode.INTERNAL_ERROR:
      return '服务器内部错误，请稍后再试。本次上传未留下半截文件，可以重试。'
    default:
      return `${err.message}。本次上传未留下半截文件，可以重试。`
  }
}
