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
 * "Failed to resolve component"。
 *
 * ⚠️ **漏注册不只是「元素不渲染」**（这是踩过的真实坑）：
 * 未注册的组件会退化成原生自定义元素，**它的具名插槽也会一起失效**。
 * 例如 `<el-tree>` 未注册时，`<template #default="{ data }">` 不再是插槽，
 * 而变成对原生元素的属性解构 → 渲染期抛
 * `TypeError: Cannot destructure property 'data' of 'undefined'`。
 * 异常沿组件树向上冒泡，Vue 拆掉整棵组件树 → **整个 `#app` 被清空**，
 * 表现为「首帧画出来、随后整页变空白」，且控制台不一定有 unhandled error。
 *
 * 排查口诀：**页面渲染成一帧后整块消失，先查 Element Plus 组件是否漏注册。**
 *
 * 样式用 `element-plus/theme-chalk/el-xxx.css` 按组件引入，
 * 主题变量覆盖（`styles/element-theme.css`）仍然生效 ——
 * 那是 CSS 变量层，与组件样式引入方式无关。
 *
 * ⚠️ **根变量来自 `theme-chalk/base.css`，别删那个 import** ——
 *    少了它，Element Plus 的 118 个根变量全部缺失，
 *    实心按钮的文字色会退化成深灰（生产环境已复现）。
 *    详见本文件下方 base.css import 处的说明。
 */

import {
  ElAlert,
  ElButton,
  ElCheckbox,
  ElDialog,
  ElDivider,
  ElDrawer,
  ElEmpty,
  ElForm,
  ElFormItem,
  ElIcon,
  ElInput,
  ElInputNumber,
  ElOption,
  ElPagination,
  ElProgress,
  ElRadio,
  ElRadioButton,
  ElRadioGroup,
  ElResult,
  ElSelect,
  ElSkeleton,
  ElSwitch,
  ElTable,
  ElTableColumn,
  ElTag,
  ElTooltip,
  ElTree,
  ElTreeSelect,
  ElUpload,
  ElDropdown,
  ElDropdownMenu,
  ElDropdownItem,
} from 'element-plus'
import zhCn from 'element-plus/es/locale/lang/zh-cn'
import type { App } from 'vue'

/**
 * Element Plus 图标组件 —— 按项目实际用到的名字逐个注册
 *
 * ⚠️ **为什么必须显式注册**（2026-11-30 修复生产缺陷）
 *
 * 项目里图标是**按名字字符串**引用的，不是按组件引用：
 *
 *   PermissionTag.vue    <component :is="ICONS[variant]" />   ICONS = { public: 'Select', ... }
 *   types/enums.ts       SOCIAL_LINK_KIND_ICONS = { github: 'Link', ... }
 *   AdminMenuItem.vue    <component :is="icon" />             icon = 'Document'
 *   MarkdownEditor.vue   <component :is="item.icon" />
 *
 * `<component :is="'Select'" />` 里的字符串走的是 Vue 的
 * **全局组件名解析** —— 只有 `app.component('Select', ...)` 注册过才有效。
 *
 * **不注册的后果不是「图标小一点」，而是图标整个消失**：
 * 未注册的组件会退化成**原生自定义元素** `<select>` / `<share>`，
 * 不渲染 SVG，而且自定义元素默认 `display: inline`、**高度为 0**
 * → 标签里的图标位置塌陷、整行基线错位。
 *
 * ⚠️ 注意 `<select>` 这个坑：Element Plus 的图标名 `Select`
 *    恰好和 HTML 原生标签 `select` 同名。退化成原生元素时
 *    浏览器会把它当**表单控件**渲染（还能被选中、能提交）——
 *    实测 `<el-icon><component :is="'Select'" /></el-icon>`
 *    渲染出 `<el-icon><select></select></el-icon>`，
 *    `select` 元素宽度被撑到整行，图标区域高度塌成 0。
 *
 * **为什么不用 `app.use(ElementPlusIconsVue)` 整包注册**：
 * 那样会把 290+ 个图标全打进 bundle。本项目只用到 35 个，
 * 逐个 import + 注册，Vite 能 tree-shake 掉其余的。
 *
 * ⚠️ **必须用具名 import，不能用 `import * as`**：
 *    命名空间导入会让 Vite 无法 tree-shake —— 实测整包 293 个图标
 *    全被打进产物（多出 ~40KB）。具名 import 只保留下面这些。
 */
import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  Brush,
  Calendar,
  ChatDotRound,
  ChatLineSquare,
  CircleCheck,
  CircleClose,
  Clock,
  Collection,
  Connection,
  Cpu,
  Delete,
  Document,
  EditPen,
  Expand,
  Fold,
  Folder,
  Grid,
  Link,
  Loading,
  Lock,
  Memo,
  Menu,
  Message,
  Minus,
  Picture,
  Plus,
  Position,
  PriceTag,
  Promotion,
  Rank,
  Reading,
  Refresh,
  Search,
  Select,
  Setting,
  Share,
  Timer,
  Top,
  Tools,
  TopRight,
  UploadFilled,
  User,
  UserFilled,
  VideoCamera,
  View,
  Warning,
  WarningFilled,
} from '@element-plus/icons-vue'
// 函数式 API（ElMessage / ElMessageBox）按需 import 时会自动带对应样式，
// 这里不用额外注册 —— 它们不是组件。
//
// ⚠️ **base.css 必须第一个 import**（方案 A，2026-11-30 修复生产缺陷）
//
// base.css 只含 Element Plus 的 **118 个根变量**（--el-color-white /
// --el-color-black / --el-component-size / --el-transition-* / --el-font-size-* 等），
// 不含任何组件样式，体积不到 2KB gzip。
//
// **不引它的后果不是「少几个变量」，而是整条 color 声明失效**：
//   .el-button--primary { --el-button-text-color: var(--el-color-white); }
//   .el-button { color: var(--el-button-text-color); }
// 变量未定义 → 引用它的自定义属性整个失效 → `color` 声明失效
// → 按钮退回浏览器默认 `color: inherit` → 继承到 body 的 #303133（深灰）
// → 主色实心按钮变成「靛蓝底 + 深灰字」，几乎读不出来（已在生产复现）。
//
// 受影响的不止按钮：所有实心按钮（success/danger/warning/info）、
// el-tag 的 solid 变体、el-switch、el-badge、el-avatar 等凡是引用
// --el-color-white / --el-color-black / --el-component-size /
// --el-transition-* / --el-font-size-* 的地方都会退化。
//
// **顺序说明**：base.css 放最前，主题覆盖（styles/element-theme.css）
// 在 main.ts 里更晚 import → 后声明者胜出 → 我们的令牌仍然赢。
// 见 src/__tests__/elementPlusRootVars.spec.ts 的回归守卫。
import 'element-plus/theme-chalk/base.css'

import 'element-plus/theme-chalk/el-alert.css'
import 'element-plus/theme-chalk/el-button.css'
import 'element-plus/theme-chalk/el-checkbox.css'
import 'element-plus/theme-chalk/el-dialog.css'
import 'element-plus/theme-chalk/el-divider.css'
import 'element-plus/theme-chalk/el-drawer.css'
import 'element-plus/theme-chalk/el-dropdown.css'
import 'element-plus/theme-chalk/el-empty.css'
import 'element-plus/theme-chalk/el-form.css'
import 'element-plus/theme-chalk/el-form-item.css'
import 'element-plus/theme-chalk/el-icon.css'
import 'element-plus/theme-chalk/el-input.css'
import 'element-plus/theme-chalk/el-input-number.css'
import 'element-plus/theme-chalk/el-option.css'
import 'element-plus/theme-chalk/el-pagination.css'
import 'element-plus/theme-chalk/el-progress.css'
import 'element-plus/theme-chalk/el-radio-button.css'
import 'element-plus/theme-chalk/el-radio.css'
import 'element-plus/theme-chalk/el-radio-group.css'
import 'element-plus/theme-chalk/el-result.css'
import 'element-plus/theme-chalk/el-select.css'
import 'element-plus/theme-chalk/el-skeleton.css'
import 'element-plus/theme-chalk/el-switch.css'
import 'element-plus/theme-chalk/el-table.css'
import 'element-plus/theme-chalk/el-tag.css'
import 'element-plus/theme-chalk/el-tooltip.css'
import 'element-plus/theme-chalk/el-tree.css'
import 'element-plus/theme-chalk/el-tree-select.css'
import 'element-plus/theme-chalk/el-upload.css'

/** 用到的组件 */
const COMPONENTS = [
  ElAlert,
  ElButton,
  ElCheckbox,
  ElDialog,
  ElDivider,
  ElDrawer,
  ElEmpty,
  ElForm,
  ElFormItem,
  ElIcon,
  ElInput,
  ElInputNumber,
  ElOption,
  ElPagination,
  ElProgress,
  ElRadio,
  ElRadioButton,
  ElRadioGroup,
  ElResult,
  ElSelect,
  ElSkeleton,
  ElSwitch,
  ElTable,
  ElTableColumn,
  ElTag,
  ElTooltip,
  ElTree,
  ElTreeSelect,
  ElUpload,
  ElDropdown,
  ElDropdownMenu,
  ElDropdownItem,
]

/**
 * 用到的图标组件
 *
 * ⚠️ **新增图标时要同步改这里** —— 漏注册不会报错，
 *    图标会静默消失（退化成原生自定义元素，高度塌成 0）。
 *
 * 已有守卫测试 `src/__tests__/elementPlusIcons.spec.ts` 会扫出遗漏。
 */
const ICON_COMPONENTS = [
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  Brush,
  Calendar,
  ChatDotRound,
  ChatLineSquare,
  CircleCheck,
  CircleClose,
  Clock,
  Collection,
  Connection,
  Cpu,
  Delete,
  Document,
  EditPen,
  Expand,
  Fold,
  Folder,
  Grid,
  Link,
  Loading,
  Lock,
  Memo,
  Menu,
  Message,
  Minus,
  Picture,
  Plus,
  Position,
  PriceTag,
  Promotion,
  Rank,
  Reading,
  Refresh,
  Search,
  Select,
  Setting,
  Share,
  Timer,
  Top,
  Tools,
  TopRight,
  UploadFilled,
  User,
  UserFilled,
  VideoCamera,
  View,
  Warning,
  WarningFilled,
]

/** 注册到 Vue 实例 */
export function setupElementPlus(app: App): void {
  for (const component of COMPONENTS) {
    app.component(component.name!, component)
  }
  // 图标按**名字字符串**被引用（`<component :is="'Select'" />`），
  // 必须全局注册 —— 见文件顶部 ICON_COMPONENTS 的说明
  for (const icon of ICON_COMPONENTS) {
    // ⚠️ 先判 icon 本身、再判 name ——
    //    名字打错时具名 import 拿到的是 `undefined`，
    //    直接读 `icon.name` 会抛裸的 TypeError（"Cannot read properties of undefined"），
    //    掩盖真正的原因（哪个名字拼错了）。
    if (!icon || !icon.name) {
      throw new Error(
        'Element Plus 图标组件缺少 name，无法全局注册 —— ' +
          '多半是 import 里的图标名拼错了（拼错的具名 import 拿到的是 undefined）。' +
          '请核对 ICON_COMPONENTS 与 @element-plus/icons-vue 的导出名是否一致。',
      )
    }
    app.component(icon.name, icon)
  }
  // locale 只影响 ElPagination / ElDatePicker 等少数组件，
  // 单独设置避免为它们引入整包
  app.config.globalProperties.$ELEMENT = { locale: zhCn }
}
