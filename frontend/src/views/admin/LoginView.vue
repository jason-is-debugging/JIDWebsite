<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { useSessionStore } from '@/stores/session'
import { useSetupStore } from '@/stores/setup'
import { useSiteConfigStore } from '@/stores/siteConfig'
import { safeRedirectFrom } from '@/router/guards'
import { clearRedirect, readRedirect } from '@/api/token'
import { ApiCode, ApiError } from '@/types/common'
import { normalizeCode } from '@/utils/error'

/**
 * 登录页
 * 错误提示不区分账号是否存在，直接展示后端 message
 */

const route = useRoute()
const router = useRouter()
const sessionStore = useSessionStore()
const setupStore = useSetupStore()
const siteConfigStore = useSiteConfigStore()

/**
 * 品牌区显示的站点名
 *
 * 站点名未配置时显示「站点后台」（界面设计 §3.7）。
 * 登录页不发请求 —— 直接读 store，配置已经在前台布局里加载过了
 */
const siteName = computed(() => siteConfigStore.config?.siteName || '站点后台')

/** 表单字段 */
const form = reactive({
  username: '',
  password: '',
})

/** 顶部错误提示 */
const errorMessage = ref('')
/** 账号锁定时的剩余分钟 */
const lockedMinutes = ref(0)
/** 提交中 */
const submitting = ref(false)

onMounted(async () => {
  // 查初始化状态，顺带拿管理员用户名做预填
  const status = await setupStore.check()
  if (status?.initialized && status.adminUsername && !form.username) {
    form.username = status.adminUsername
  }
})

/**
 * 提交登录
 * 成功后跳回原始目标地址（只接受站内相对路径，防开放重定向）
 */
async function handleSubmit(): Promise<void> {
  if (submitting.value) return
  errorMessage.value = ''
  lockedMinutes.value = 0

  if (!form.username.trim()) {
    errorMessage.value = '请输入用户名'
    return
  }
  if (!form.password) {
    errorMessage.value = '请输入密码'
    return
  }

  submitting.value = true
  try {
    await sessionStore.login(form.username.trim(), form.password)
    ElMessage.success('登录成功')
    // 优先用 query 里的 redirect（守卫写入），其次用 sessionStorage 暂存的地址
    const target = safeRedirectFrom(route.query.redirect) ?? safeRedirectFrom(readRedirect()) ?? '/admin/site-config'
    clearRedirect()
    await router.replace(target)
  } catch (err) {
    handleLoginError(err)
    // 失败时保留已填内容，不清表单
  } finally {
    submitting.value = false
  }
}

/**
 * 区分错误码给出不同表现
 * - 20003 账号锁定是 429 不是 401，留在登录页并显示倒计时提示
 * - 70002 站点未初始化 → 跳初始化页
 */
function handleLoginError(err: unknown): void {
  if (!(err instanceof ApiError)) {
    errorMessage.value = '登录失败，请稍后再试'
    return
  }

  const code = normalizeCode(err.code)

  if (code === ApiCode.ACCOUNT_LOCKED) {
    // 文案里带"请 N 分钟后再试"，把分钟数提取出来做倒计时提示
    lockedMinutes.value = extractMinutes(err.message)
    errorMessage.value = err.message || '登录失败次数过多，账号已被临时锁定'
    return
  }

  if (code === ApiCode.NOT_INITIALIZED) {
    void router.replace('/admin/setup')
    return
  }

  // 20004 等其余情况：直接展示后端文案，不二次包装，避免泄露账号存在性
  errorMessage.value = err.message || '用户名或密码错误'
}

/** 从"请 12 分钟后再试"这类文案里提取分钟数 */
function extractMinutes(message: string): number {
  const matched = message.match(/(\d+)\s*分钟/)
  return matched ? Number(matched[1]) : 0
}
</script>

<template>
  <div class="login-view front-scope">
    <div class="login-view__card">
      <div class="login-view__brand">
        <span class="login-view__logo">J</span>
        <span class="login-view__site-name">{{ siteName }}</span>
      </div>

      <h1 class="login-view__title">登录后台</h1>
      <p class="login-view__subtitle">使用管理员账号进入管理后台</p>

      <el-alert
        v-if="errorMessage"
        :title="errorMessage"
        type="error"
        :closable="false"
        show-icon
        class="login-view__alert"
      />

      <el-form
        class="login-view__form"
        label-position="top"
        :model="form"
        @submit.prevent="handleSubmit"
      >
        <el-form-item label="用户名" prop="username">
          <el-input
            v-model="form.username"
            placeholder="请输入用户名"
            autocomplete="username"
            size="large"
            :prefix-icon="'User'"
            :disabled="submitting"
            @input="errorMessage = ''"
          />
        </el-form-item>

        <el-form-item label="密码" prop="password">
          <el-input
            v-model="form.password"
            type="password"
            placeholder="请输入密码"
            autocomplete="current-password"
            size="large"
            show-password
            :prefix-icon="'Lock'"
            :disabled="submitting"
            @input="errorMessage = ''"
            @keyup.enter="handleSubmit"
          />
        </el-form-item>

        <el-button
          type="primary"
          size="large"
          class="login-view__submit"
          :loading="submitting"
          @click="handleSubmit"
        >
          登 录
        </el-button>
      </el-form>
    </div>

    <RouterLink to="/" class="login-view__back">返回首页</RouterLink>
  </div>
</template>

<style scoped>
.login-view {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--space-5);
  min-height: 100vh;
  padding: var(--space-6) var(--space-5);
  background-color: var(--color-bg-base);
}

.login-view__card {
  width: 100%;
  max-width: 400px;
  padding: var(--space-6);
  border: 1px solid var(--color-border-light);
  border-radius: var(--radius-lg);
  background-color: var(--color-bg-surface);
  box-shadow: var(--shadow-3);
}

.login-view__brand {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-2);
  margin-bottom: var(--space-5);
}

.login-view__logo {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 32px;
  height: 32px;
  border-radius: var(--radius-sm);
  background-color: var(--color-primary);
  color: var(--color-text-inverse);
  font-size: var(--font-size-body-lg);
  font-weight: 700;
}

.login-view__site-name {
  font-size: var(--font-size-body-lg);
  font-weight: 600;
  color: var(--color-text-primary);
}

.login-view__title {
  font-size: var(--font-size-h2);
  font-weight: 600;
  line-height: 32px;
  text-align: center;
}

.login-view__subtitle {
  margin-top: var(--space-1);
  margin-bottom: var(--space-5);
  font-size: var(--font-size-body);
  color: var(--color-text-secondary);
  text-align: center;
}

.login-view__alert {
  margin-bottom: var(--space-4);
}

.login-view__form {
  display: flex;
  flex-direction: column;
}

.login-view__submit {
  width: 100%;
  margin-top: var(--space-2);
}

.login-view__back {
  font-size: var(--font-size-body);
  color: var(--color-text-secondary);
}

.login-view__back:hover {
  color: var(--color-primary);
}

@media (max-width: 767px) {
  .login-view {
    background-color: var(--color-bg-surface);
  }

  .login-view__card {
    max-width: none;
    padding: var(--space-5);
    border: none;
    box-shadow: none;
  }
}
</style>
