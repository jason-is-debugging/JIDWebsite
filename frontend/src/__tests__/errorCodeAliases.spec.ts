import { describe, expect, it } from 'vitest'
import { messageForCode, normalizeCode } from '@/utils/error'
import { parseEnvelope } from '@/api/token'
import { ApiCode } from '@/types/common'

/**
 * 错误码别名回归（2026-11-30）
 *
 * ## 曾经的 bug
 *
 * `utils/error.ts` 有一张「契约兼容别名」表：
 *
 * ```ts
 * const CODE_ALIASES: Record<number, number> = {
 *   60005: ApiCode.ALREADY_INITIALIZED,
 *   40005: ApiCode.USERNAME_TAKEN,   // ← 阶段三把这个码占用了
 * }
 * ```
 *
 * 那时后端还没实现这两个码，契约文档里却出现过它们，所以做了别名映射
 * 「无论后端最终改哪边前端都能跑」。
 *
 * 后端后来**实际实现**了它们（`src/error/mod.rs`）：
 * `ALREADY_INITIALIZED = 70001`、`USERNAME_TAKEN = 70003` ——
 * 从来不返回 60005 / 40005。别名是死代码。
 *
 * 而阶段三把 `40005` 定为 `CONTENT_MODIFIED`（乐观并发冲突）。
 *
 * ## 后果（为什么这个别名必须删）
 *
 * ① 并发冲突的兜底文案显示成「该用户名已被占用，请换一个」
 *
 * ② **更严重**：按 code 分支的冲突处理逻辑**永远走不到** ——
 *    `normalizeCode(40005)` 把它改写成 70003，
 *    于是 `err.code === ApiCode.CONTENT_MODIFIED` 恒为 false。
 *    前端拿不到冲突信号 → 走普通错误分支 → **丢掉稿子**。
 */

describe('错误码别名', () => {
  it('40005 不再被改写成 USERNAME_TAKEN', () => {
    expect(normalizeCode(ApiCode.CONTENT_MODIFIED)).toBe(ApiCode.CONTENT_MODIFIED)
    expect(ApiCode.CONTENT_MODIFIED).toBe(40005)
  })

  it('60005 不再被改写成 ALREADY_INITIALIZED', () => {
    expect(normalizeCode(60005)).toBe(60005)
  })

  it('并发冲突的兜底文案不是「用户名已被占用」', () => {
    const msg = messageForCode(ApiCode.CONTENT_MODIFIED)
    expect(msg).not.toContain('用户名')
    expect(msg).toContain('已被修改')
  })

  it('用户名冲突的码 70003 仍能取到自己的文案', () => {
    expect(messageForCode(ApiCode.USERNAME_TAKEN)).toContain('用户名')
  })
})

describe('乐观并发冲突的错误体解析', () => {
  it('解析出结构化的 expected_revision / current_revision', () => {
    // 契约 §4.5 要求的错误体。前端要拿 current_revision 实现
    // 「用我的覆盖」—— 带上最新版本号重发一次 PUT。
    const envelope = parseEnvelope({
      code: 40005,
      message: '文章已被修改，请刷新后重试',
      data: null,
      request_id: 'req-1',
      errors: [
        {
          field: 'revision',
          message: '文章已被修改，请刷新后重试',
          expected_revision: 7,
          current_revision: 9,
        },
      ],
    })

    expect(envelope).not.toBeNull()
    expect(envelope!.code).toBe(40005)
    expect(envelope!.errors).toHaveLength(1)
    expect(envelope!.errors![0].field).toBe('revision')
    expect(envelope!.errors![0].expected_revision).toBe(7)
    expect(envelope!.errors![0].current_revision).toBe(9)
  })

  it('版本号缺失时是 undefined，不是 0', () => {
    // ⚠️ 不能把缺失当 0 —— 「用我的覆盖」会拿 0 去重发，
    // 那等于把文章的版本号重置了。
    const envelope = parseEnvelope({
      code: 40005,
      message: '文章已被修改',
      data: null,
      errors: [{ field: 'revision', message: '文章已被修改' }],
    })

    expect(envelope!.errors![0].expected_revision).toBeUndefined()
    expect(envelope!.errors![0].current_revision).toBeUndefined()
  })

  it('errors 缺失时整个字段是 undefined（不是空数组）', () => {
    const envelope = parseEnvelope({
      code: 40005,
      message: '文章已被修改',
      data: null,
    })

    expect(envelope!.errors).toBeUndefined()
  })
})
