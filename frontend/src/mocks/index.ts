/**
 * mock 数据总入口
 *
 * 只在 VITE_USE_MOCK=true 时启用。
 * 后端就绪后把 .env 里的 VITE_USE_MOCK 改成 false 即可，
 * 业务代码不需要任何改动
 */

/** 是否启用 mock —— 读环境变量，非 'false' 的字符串都算启用 */
export const USE_MOCK = import.meta.env.VITE_USE_MOCK === 'true'

export * from '@/mocks/siteConfigApi'
