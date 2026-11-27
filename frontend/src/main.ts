import { createApp } from 'vue'
import { createPinia } from 'pinia'
import ElementPlus from 'element-plus'
import zhCn from 'element-plus/es/locale/lang/zh-cn'
import 'element-plus/dist/index.css'

import App from '@/App.vue'
import { router } from '@/router'
import { setRedirectImplementation, setTokenProvider } from '@/api/token'
import { useSessionStore } from '@/stores/session'

import '@/styles/tokens.css'
import '@/styles/reset.css'
import '@/styles/element-theme.css'
import '@/styles/layout.css'
import '@/styles/markdown.css'

const app = createApp(App)
const pinia = createPinia()

app.use(pinia)
app.use(router)
app.use(ElementPlus, { locale: zhCn })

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
