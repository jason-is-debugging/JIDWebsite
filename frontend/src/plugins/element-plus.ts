/**
 * Element Plus 按需引入
 *
 * ## 为什么不用整包
 *
 * `app.use(ElementPlus)` 会把 Element Plus **全部组件**打进 bundle。
 * 实测 `vendor-element` chunk gzip **419 KB，占首屏 68%**
 * （低配部署可行性报告 §2.1）。而本站实际只用到 22 个组件。
 *
 * ## 现在的做法
 *
 * 显式注册用到的组件 —— Vite 的 tree-shaking 会把没用到的组件摇掉。
 * 不用 `unplugin-vue-components` 插件：显式注册更直白，也不多一个依赖。
 *
 * **新增组件时要同步改这里** —— 漏了会在运行时报
 * "Failed to resolve component"，模板里表现为元素不渲染。
 *
 * 样式用 `element-plus/theme-chalk/el-xxx.css` 按组件引入，
 * 主题变量覆盖（`styles/element-theme.css`）仍然生效 ——
 * 那是 CSS 变量层，与组件样式引入方式无关。
 */

import {
  ElAlert,
  ElButton,
  ElDivider,
  ElDrawer,
  ElEmpty,
  ElForm,
  ElFormItem,
  ElIcon,
  ElInput,
  ElInputNumber,
  ElOption,
  ElRadioButton,
  ElRadioGroup,
  ElResult,
  ElSelect,
  ElSwitch,
  ElTag,
  ElTooltip,
  ElUpload,
} from 'element-plus'
import zhCn from 'element-plus/es/locale/lang/zh-cn'
import type { App } from 'vue'

// 函数式 API（ElMessage / ElMessageBox）按需 import 时会自动带对应样式，
// 这里不用额外注册 —— 它们不是组件。
import 'element-plus/theme-chalk/el-alert.css'
import 'element-plus/theme-chalk/el-button.css'
import 'element-plus/theme-chalk/el-divider.css'
import 'element-plus/theme-chalk/el-drawer.css'
import 'element-plus/theme-chalk/el-empty.css'
import 'element-plus/theme-chalk/el-form.css'
import 'element-plus/theme-chalk/el-form-item.css'
import 'element-plus/theme-chalk/el-icon.css'
import 'element-plus/theme-chalk/el-input.css'
import 'element-plus/theme-chalk/el-input-number.css'
import 'element-plus/theme-chalk/el-option.css'
import 'element-plus/theme-chalk/el-radio-button.css'
import 'element-plus/theme-chalk/el-radio-group.css'
import 'element-plus/theme-chalk/el-result.css'
import 'element-plus/theme-chalk/el-select.css'
import 'element-plus/theme-chalk/el-switch.css'
import 'element-plus/theme-chalk/el-tag.css'
import 'element-plus/theme-chalk/el-tooltip.css'
import 'element-plus/theme-chalk/el-upload.css'

/** 用到的组件 */
const COMPONENTS = [
  ElAlert,
  ElButton,
  ElDivider,
  ElDrawer,
  ElEmpty,
  ElForm,
  ElFormItem,
  ElIcon,
  ElInput,
  ElInputNumber,
  ElOption,
  ElRadioButton,
  ElRadioGroup,
  ElResult,
  ElSelect,
  ElSwitch,
  ElTag,
  ElTooltip,
  ElUpload,
]

/** 注册到 Vue 实例 */
export function setupElementPlus(app: App): void {
  for (const component of COMPONENTS) {
    app.component(component.name!, component)
  }
  // locale 只影响 ElPagination / ElDatePicker 等少数组件，
  // 单独设置避免为它们引入整包
  app.config.globalProperties.$ELEMENT = { locale: zhCn }
}
