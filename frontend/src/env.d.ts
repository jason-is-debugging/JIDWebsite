/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** 后端 API 根路径，开发期经 Vite 代理转发到本地后端 */
  readonly VITE_API_BASE_URL?: string
  /**
   * 是否启用接口 mock 兜底（后端未就绪时让界面可独立跑起来）
   *
   * 只在开发模式生效 —— 生产构建恒定关闭，
   * 见 src/mocks/index.ts 里 import.meta.env.DEV 的 gate
   */
  readonly VITE_USE_MOCK?: string
  /** 开发期 vite proxy 的后端地址，覆盖 vite.config.ts 里的默认值 */
  readonly VITE_DEV_API_TARGET?: string
}

interface ImportMeta {
  readonly env: ImportMetaEnv
  /**
   * 是否处于开发模式
   *
   * Vite 在构建期把它静态替换成常量（生产 false / 开发 true），
   * 因此可以安全地用它 gate 掉只该在开发期存在的代码分支
   */
  readonly DEV: boolean
  /** 当前构建模式 */
  readonly MODE: string
  /** 是否处于生产构建 */
  readonly PROD: boolean
}
