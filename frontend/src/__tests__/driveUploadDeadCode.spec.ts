import { describe, it, expect } from 'vitest'
import { readdirSync, readFileSync, existsSync } from 'node:fs'
import { join } from 'node:path'
import { ApiCode, ApiError } from '@/types/common'
import {
  describeUploadError,
  DRIVE_MAX_UPLOAD_SIZE_MB,
  DRIVE_ROOT_ID,
} from '@/utils/driveConstants'

/**
 * 死代码清理 + 重复常量收口
 *
 * ## 删掉了什么
 *
 * `frontend/src/composables/useDriveUpload.ts`（130 行）**全仓库无人 import**，
 * 与 `DriveUploadDialog.vue` 是同一件事的两份实现：
 *
 * - 重复的 `MAX_SIZE_MB = 100`（契约 §1.5）
 * - 重复的 `describeUploadError`（而且两份**文案还不一样** ——
 *   一处叫「文件名不合法」，另一处叫「不允许上传该类型的文件」）
 *
 * 项目约定「小而精的模块化」「不引入重复功能的依赖」「不过度抽象」——
 * 重复实现的依赖是最典型的负资产。
 *
 * ## 重复常量统一到哪
 *
 * `frontend/src/utils/driveConstants.ts` —— **唯一的实现**。
 */

const SRC = join(process.cwd(), 'src')

/** 递归列出 src 下所有源码文件 */
function listSourceFiles(dir: string): string[] {
  const out: string[] = []
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name)
    if (entry.isDirectory()) {
      out.push(...listSourceFiles(full))
    } else if (/\.(ts|vue)$/.test(entry.name)) {
      out.push(full)
    }
  }
  return out
}

describe('死代码清理 —— useDriveUpload', () => {
  it('composables/useDriveUpload.ts 已删除', () => {
    expect(existsSync(join(SRC, 'composables/useDriveUpload.ts'))).toBe(false)
  })

  it('全仓库没有任何地方 import 它', () => {
    const offenders = listSourceFiles(SRC)
      .map((f) => ({ f, content: readFileSync(f, 'utf-8') }))
      .filter(({ content }) => /from\s+['"].*useDriveUpload['"]/.test(content))
      .map(({ f }) => f)
    expect(offenders).toEqual([])
  })

  it('没有第二份 describeUploadError 实现（文案不会各说各话）', () => {
    const offenders = listSourceFiles(SRC)
      .map((f) => ({ f, content: readFileSync(f, 'utf-8') }))
      // 排除共享实现本身与测试文件
      .filter(
        ({ f, content }) =>
          !f.endsWith('driveConstants.ts') &&
          !f.includes('__tests__') &&
          /function\s+describeUploadError/.test(content),
      )
      .map(({ f }) => f)
    expect(offenders).toEqual([])
  })

  it('网盘上传路径上没有第二份 MAX_SIZE_MB（上传上限只有一处定义）', () => {
    const offenders = listSourceFiles(join(SRC, 'components/admin'))
      .map((f) => ({ f, content: readFileSync(f, 'utf-8') }))
      .filter(
        ({ f, content }) =>
          !f.endsWith('driveConstants.ts') &&
          !f.includes('__tests__') &&
          /const\s+MAX_SIZE_MB\s*=/.test(content),
      )
      .map(({ f }) => f)
    expect(offenders).toEqual([])
  })

  it('上传对话框用的是共享常量，不是自己抄一份', () => {
    const content = readFileSync(join(SRC, 'components/admin/DriveUploadDialog.vue'), 'utf-8')
    expect(content).toContain('DRIVE_MAX_UPLOAD_SIZE_MB')
    expect(content).toContain('describeUploadError')
    // 自己抄一份的痕迹
    expect(content).not.toMatch(/const\s+MAX_SIZE_MB\s*=/)
    expect(content).not.toMatch(/function\s+describeError/)
  })
})

describe('共享常量 —— driveConstants', () => {
  it('根节点 ID 是 1（契约 §2.2）', () => {
    expect(DRIVE_ROOT_ID).toBe(1)
  })

  it('单文件上传上限是 100 MB（契约 §1.5）', () => {
    expect(DRIVE_MAX_UPLOAD_SIZE_MB).toBe(100)
  })

  it('describeUploadError 覆盖各错误码，且文案说明「未留下半截文件」', () => {
    expect(describeUploadError(new ApiError(ApiCode.NAME_CONFLICT, '重名'))).toContain('同名')
    expect(describeUploadError(new ApiError(ApiCode.INVALID_FILE_NAME, '非法'))).toContain('不合法')
    expect(describeUploadError(new ApiError(ApiCode.PAYLOAD_TOO_LARGE, '太大'))).toContain('100 MB')
    expect(describeUploadError(new ApiError(ApiCode.PARAM_MISSING, '缺参'))).toContain('选择')
    expect(describeUploadError(new ApiError(ApiCode.INTERNAL_ERROR, '崩了'))).toContain('半截文件')
    // 网络错误（非 ApiError）
    expect(describeUploadError(new Error('network'))).toContain('重试')
  })
})
