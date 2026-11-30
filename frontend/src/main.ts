import { createApp } from 'vue'
import { createPinia } from 'pinia'

import App from '@/App.vue'
import { router } from '@/router'
import { setRedirectImplementation, setTokenProvider } from '@/api/token'
import { useSessionStore } from '@/stores/session'
import { setupElementPlus } from '@/plugins/element-plus'

import '@/styles/tokens.css'
import '@/styles/reset.css'
import '@/styles/element-theme.css'
import '@/styles/layout.css'
import '@/styles/markdown.css'
import '@/styles/blog.css'

const app = createApp(App)
const pinia = createPinia()

app.use(pinia)
app.use(router)
// 按需注册 Element Plus 组件 —— 不用 app.use(ElementPlus) 整包引入
setupElementPlus(app)

/**
 * 把会话 token 注入 api 层
 * api 层不反向依赖 store，避免循环引用
 */
setTokenProvider(() => useSessionStore().token)

/**
 * 401 时的跳转实现注入 api 层
 * 记录原始目标地址，登录后跳回
 */
setRedirectImplementation((target) => {
  const redirect = target ? `?redirect=${encodeURIComponent(target)}` : ''
  void router.replace(`/admin/login${redirect}`)
})

app.mount('#app')
