/**
 * 开发期 mock 开关
 * 由 .env 的 VITE_USE_MOCK 控制，生产构建不启用
 */
export const USE_MOCK = import.meta.env.VITE_USE_MOCK === 'true'
