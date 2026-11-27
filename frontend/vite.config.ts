import { fileURLToPath, URL } from 'node:url'
import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

/**
 * Vite 配置
 *
 * - /api 开头的请求代理到本地后端，开发期避免跨域
 * - 分包：把 vue / element-plus / axios 等大依赖拆开，首屏只加载必要部分
 */
export default defineConfig({
  plugins: [vue()],

  resolve: {
    alias: {
      '@': fileURLToPath(new URL('./src', import.meta.url)),
    },
  },

  server: {
    port: 5173,
    // 开发期代理到后端；后端端口由 backend 侧约定
    proxy: {
      '/api': {
        target: 'http://127.0.0.1:8787',
        changeOrigin: true,
      },
    },
  },

    build: {
      target: 'es2022',
      chunkSizeWarningLimit: 900,
      rollupOptions: {
        output: {
          // 手动分包：把不常变的第三方依赖与业务代码分开，便于缓存
          manualChunks: {
            'vendor-vue': ['vue', 'vue-router', 'pinia'],
            // Element Plus 走按需引入（src/plugins/element-plus.ts），
            // 不在这里整包分块 —— 否则会把所有组件都打进首屏
            'vendor-markdown': ['markdown-it', 'dompurify'],
          },
        },
      },
    },
})
