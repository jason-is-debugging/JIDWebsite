/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** 后端 API 根路径，开发期经 Vite 代理转发到本地后端 */
  readonly VITE_API_BASE_URL?: string
  /** 是否启用接口 mock 兜底（后端未就绪时让界面可独立跑起来） */
  readonly VITE_USE_MOCK?: string
}

interface ImportMeta {
  readonly env: ImportMetaEnv
}
