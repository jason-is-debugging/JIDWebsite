<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { useRouter } from 'vue-router'
import { ElMessage } from 'element-plus'
import { createAdmin } from '@/api/auth'
import { useSessionStore } from '@/stores/session'
import { useSetupStore } from '@/stores/setup'
import { ApiCode, ApiError } from '@/types/common'
import { normalizeCode } from '@/utils/error'

/**
 * 初始化页 —— 设定唯一的管理员账号，只可成功一次
 * 页面无返回链接、无「以后再说」，避免中途离开导致后台锁死
 */

const router = useRouter()
const sessionStore = useSessionStore()
const setupStore = useSetupStore()

/** 表单字段 */
const form = reactive({
  username: '',
  password: '',
  password_confirm: '',
})

/** 顶部汇总错误 */
const errorMessage = ref('')
/** 字段级错误 */
const fieldErrors = reactive<Record<string, string>>({
  username: '',
  password: '',
  password_confirm: '',
})
/** 提交中 */
const submitting = ref(false)

onMounted(async () => {
  const status = await setupStore.check()
  // 已初始化则本页面永久不可达，绕过路由守卫直达也要拦一次
  if (status?.initialized === true) {
    await router.replace('/admin/login')
  }
})

/** 用户名格式校验 —— 契约 §3.3.2 */
function validateUsername(): string {
  const value = form.username.trim()
  if (!value) return '请输入用户名'
  if (value.length < 3) return '用户名至少 3 个字符'
  if (value.length > 32) return '用户名不能超过 32 个字符'
  if (!/^[A-Za-z0-9_-]{3,32}$/.test(value)) {
    return '用户名只能包含字母、数字、下划线和短横线'
  }
  if (/^\d+$/.test(value)) return '用户名不能是纯数字'
  return ''
}

/**
 * 密码强度判定
 * 规则来自契约 §3.3.2：8–72 字符，必须同时含字母和数字，不可含空白字符
 * UI 强度条按更细的三档展示，但提交门槛仍是契约的 8 位
 */
const passwordStrength = computed<'none' | 'weak' | 'medium' | 'strong'>(() => {
  const value = form.password
  if (!value) return 'none'

  const hasLetter = /[A-Za-z]/.test(value)
  const hasDigit = /\d/.test(value)
  let score = 0
  if (value.length >= 8) score += 1
  if (value.length >= 12) score += 1
  if (hasLetter && hasDigit) score += 1
  if (value.length >= 16 && /[^A-Za-z0-9]/.test(value)) score += 1

  if (score >= 3) return 'strong'
  if (score === 2) return 'medium'
  return 'weak'
})

/** 强度条文案，说明具体缺什么 */
const passwordStrengthText = computed(() => {
  const value = form.password
  if (!value) return ''
  const issues: string[] = []
  if (value.length < 8) issues.push('至少 8 位')
  else if (value.length < 10) issues.push('建议 10 位以上')
  if (!/[A-Za-z]/.test(value)) issues.push('需包含字母')
  if (!/\d/.test(value)) issues.push('需包含数字')
  if (/\s/.test(value)) issues.push('不能包含空格')
  if (issues.length === 0) return '强度：强'
  return `强度：${passwordStrength.value === 'medium' ? '中' : '弱'}（${issues.join('、')}）`
})

function validatePassword(): string {
  const value = form.password
  if (!value) return '请输入密码'
  if (value.length < 8) return '密码长度不能少于 8 位'
  if (value.length > 72) return '密码长度不能超过 72 位'
  if (!/[A-Za-z]/.test(value)) return '密码必须包含字母'
  if (!/\d/.test(value)) return '密码必须包含数字'
  if (/\s/.test(value)) return '密码不能包含空白字符'
  return ''
}

function validateConfirm(): string {
  if (!form.password_confirm) return '请再次输入密码'
  if (form.password_confirm !== form.password) return '两次输入的密码不一致'
  return ''
}

/** 失焦时校验单个字段 */
function validateField(field: 'username' | 'password' | 'password_confirm'): void {
  if (field === 'username') fieldErrors.username = validateUsername()
  else if (field === 'password') fieldErrors.password = validatePassword()
  else fieldErrors.password_confirm = validateConfirm()
}

/** 提交初始化 */
async function handleSubmit(): Promise<void> {
  if (submitting.value) return
  errorMessage.value = ''
  fieldErrors.username = validateUsername()
  fieldErrors.password = validatePassword()
  fieldErrors.password_confirm = validateConfirm()

  if (fieldErrors.username || fieldErrors.password || fieldErrors.password_confirm) {
    errorMessage.value = '请先修正表单中的问题'
    return
  }

  submitting.value = true
  try {
    const result = await createAdmin({
      username: form.username.trim(),
      password: form.password,
      password_confirm: form.password_confirm,
    })

    // 契约：初始化接口直接返回 token，自动登录，不需要再去登录页输一次密码
    sessionStore.setSession(
      result.token,
      {
        id: result.id,
        username: result.username,
        role: 'admin',
        created_at: result.created_at,
      },
      result.expires_at,
    )
    setupStore.markInitialized(result.username)
    ElMessage.success('初始化完成，已自动登录')
    await router.replace('/admin/site-config')
  } catch (err) {
    handleSetupError(err)
  } finally {
    submitting.value = false
  }
}

/** 区分错误码给出不同表现 */
function handleSetupError(err: unknown): void {
  if (!(err instanceof ApiError)) {
    errorMessage.value = '初始化失败，请稍后再试'
    return
  }

  const code = normalizeCode(err.code)

  // 已被别人抢先初始化：这是正常分支，跳回后台而不是显示红色错误
  if (code === ApiCode.ALREADY_INITIALIZED) {
    setupStore.markInitialized()
    ElMessage.info('站点已完成初始化')
    void router.replace('/admin/login')
    return
  }

  // 用户名已占用：真正的表单错误，留在本页并高亮用户名输入框
  if (code === ApiCode.USERNAME_TAKEN) {
    fieldErrors.username = err.message || '该用户名已被占用'
    errorMessage.value = err.message || '该用户名已被占用'
    return
  }

  errorMessage.value = err.message || '初始化失败，请检查输入内容'
}
</script>

<template>
  <div class="setup-view front-scope">
    <div class="setup-view__card">
      <!-- 不可逆警告：固定显示，不可折叠 -->
      <div class="setup-view__warning">
        <el-icon class="setup-view__warning-icon"><Warning /></el-icon>
        <div class="setup-view__warning-body">
          <p class="setup-view__warning-title">一次性操作</p>
          <p class="setup-view__warning-text">
            此操作只能进行一次，完成后永久关闭且无法再创建账号。密码无法找回，请自行牢记。
          </p>
        </div>
      </div>

      <h1 class="setup-view__title">初始化站点</h1>
      <p class="setup-view__subtitle">创建唯一的管理员账号</p>

      <el-alert
        v-if="errorMessage"
        :title="errorMessage"
        type="error"
        :closable="false"
        show-icon
        class="setup-view__alert"
      />

      <el-form class="setup-view__form" label-position="top" @submit.prevent="handleSubmit">
        <el-form-item label="用户名" :error="fieldErrors.username">
          <el-input
            v-model="form.username"
            placeholder="3–32 个字符，字母、数字、下划线或短横线"
            autocomplete="username"
            size="large"
            :prefix-icon="'User'"
            :disabled="submitting"
            @blur="validateField('username')"
            @input="fieldErrors.username = ''"
          />
        </el-form-item>

        <el-form-item label="密码" :error="fieldErrors.password">
          <el-input
            v-model="form.password"
            type="password"
            placeholder="至少 8 位，需同时包含字母和数字"
            autocomplete="new-password"
            size="large"
            show-password
            :prefix-icon="'Lock'"
            :disabled="submitting"
            @blur="validateField('password')"
            @input="fieldErrors.password = ''"
          />

          <!-- 密码强度条 -->
          <div class="setup-view__strength">
            <div class="setup-view__strength-bar">
              <span
                class="setup-view__strength-segment"
                :class="`setup-view__strength-segment--${passwordStrength}`"
              />
              <span
                class="setup-view__strength-segment"
                :class="`setup-view__strength-segment--${passwordStrength}`"
              />
              <span
                class="setup-view__strength-segment"
                :class="`setup-view__strength-segment--${passwordStrength}`"
              />
            </div>
            <span class="setup-view__strength-text">{{ passwordStrengthText }}</span>
          </div>
        </el-form-item>

        <el-form-item label="确认密码" :error="fieldErrors.password_confirm">
          <el-input
            v-model="form.password_confirm"
            type="password"
            placeholder="再次输入密码"
            autocomplete="new-password"
            size="large"
            show-password
            :prefix-icon="'Lock'"
            :disabled="submitting"
            @blur="validateField('password_confirm')"
            @input="fieldErrors.password_confirm = ''"
            @keyup.enter="handleSubmit"
          />
        </el-form-item>

        <el-button
          type="primary"
          size="large"
          class="setup-view__submit"
          :loading="submitting"
          @click="handleSubmit"
        >
          创建管理员账号
        </el-button>
      </el-form>
    </div>
  </div>
</template>

<style scoped>
.setup-view {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 100vh;
  padding: var(--space-6) var(--space-5);
  background-color: var(--color-bg-base);
}

.setup-view__card {
  width: 100%;
  max-width: 480px;
  padding: var(--space-6);
  border: 1px solid var(--color-border-light);
  border-radius: var(--radius-lg);
  background-color: var(--color-bg-surface);
  box-shadow: var(--shadow-3);
}

/* 橙底 + 橙左边框的警告条 */
.setup-view__warning {
  display: flex;
  gap: var(--space-3);
  padding: var(--space-4);
  border-left: 3px solid var(--color-warning);
  border-radius: var(--radius-md);
  background-color: var(--color-warning-light-9);
}

.setup-view__warning-icon {
  flex-shrink: 0;
  font-size: 20px;
  color: var(--color-warning);
}

.setup-view__warning-title {
  font-size: var(--font-size-body);
  font-weight: 600;
  color: var(--color-text-primary);
}

.setup-view__warning-text {
  margin-top: var(--space-1);
  font-size: var(--font-size-caption);
  line-height: 20px;
  color: var(--color-text-regular);
}

.setup-view__title {
  margin-top: var(--space-5);
  font-size: var(--font-size-h2);
  font-weight: 600;
  line-height: 32px;
}

.setup-view__subtitle {
  margin-top: var(--space-1);
  margin-bottom: var(--space-5);
  font-size: var(--font-size-body);
  color: var(--color-text-secondary);
}

.setup-view__alert {
  margin-bottom: var(--space-4);
}

.setup-view__form {
  display: flex;
  flex-direction: column;
}

.setup-view__strength {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  width: 100%;
  margin-top: var(--space-2);
}

.setup-view__strength-bar {
  display: flex;
  gap: var(--space-1);
  flex: 1;
}

.setup-view__strength-segment {
  flex: 1;
  height: 4px;
  border-radius: var(--radius-sm);
  background-color: var(--color-bg-subtle);
  transition: background-color var(--duration-fast) var(--ease-standard);
}

.setup-view__strength-segment--weak {
  background-color: var(--color-danger);
}

.setup-view__strength-segment--medium {
  background-color: var(--color-warning);
}

.setup-view__strength-segment--strong {
  background-color: var(--color-success);
}

.setup-view__strength-text {
  flex-shrink: 0;
  font-size: var(--font-size-micro);
  color: var(--color-text-secondary);
}

.setup-view__submit {
  width: 100%;
  margin-top: var(--space-2);
}

@media (max-width: 767px) {
  .setup-view {
    background-color: var(--color-bg-surface);
  }

  .setup-view__card {
    max-width: none;
    padding: var(--space-5);
    border: none;
    box-shadow: none;
  }
}
</style>
