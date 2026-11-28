import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import { fileURLToPath, URL } from 'node:url'

export default defineConfig({
  plugins: [vue()],
  resolve: { alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) } },
  test: {
    environment: 'jsdom',
    globals: true,
    // ⚠️ 与 tsconfig.json 的 exclude 保持一致 ——
    //    一次性排查脚本不参与单测，保证「类型检查 / 单测」两边看到的是同一批正式代码。
    exclude: ['**/node_modules/**', '**/dist/**', 'src/**/*-temp.spec.ts'],
  },
})
