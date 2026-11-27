/**
 * mock 数据总入口
 *
 * **生产构建恒定关闭 mock。**
 *
 * 为什么用 `import.meta.env.DEV` 把关：
 * Vite 在构建期把 `import.meta.env.DEV` 静态替换成常量 —— 生产为 `false`、
 * 开发为 `true`。`false && ...` 会被 Rollup 整段折叠掉，
 * 连同 mock 模块的 import 一起从产物里剔除，mock 数据不会残留在生产 bundle 中。
 *
 * 只看 `VITE_USE_MOCK` 是不够的：它会被打进 bundle，环境变量被误设成
 * true 时生产包照样走 mock（历史上就是这么出的假数据事故）。
 *
 * 双重条件缺一不可：
 * - `import.meta.env.DEV` —— 编译期常量，生产构建恒 false，兜底
 * - `VITE_USE_MOCK` —— 开发期的显式开关，默认关
 */

/**
 * 开发期是否启用 mock
 *
 * ⚠️ 这个常量必须在**调用点**直接判断（`if (DEV_MOCK) { ... }`），
 *    不要写成 `const useMock = DEV_MOCK` 再判断 `useMock` ——
 *    跨模块的 const 引用 Rollup 折叠不掉，mock 数据会残留在生产 bundle 里。
 *
 * 生产构建恒为 false；开发期需显式开启（`pnpm dev:mock`）才为 true
 */
export const DEV_MOCK = import.meta.env.DEV && import.meta.env.VITE_USE_MOCK === 'true'

export * from '@/mocks/siteConfigApi'
