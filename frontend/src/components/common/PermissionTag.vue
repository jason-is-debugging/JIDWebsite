<script setup lang="ts">
/**
 * 权限标记 —— 单枚状态标签
 *
 * ⚠️ **必须「图标 + 文字 + 颜色」三重编码**（UI 无障碍要求）。
 *    禁只有颜色的圆点 —— 色觉障碍用户靠图标和文字也要能分辨。
 *
 * ⚠️ **颜色语义不可挪用**：
 *    绿=公开 / 橙=私有（自己设的）/ 蓝=继承 / 紫=被祖先阻断。
 *    阻断紫是唯一"自身标记与实际生效不一致"的场合，
 *    用橙会与「自己设的私有」混淆 —— 两者的处置方式完全相反。
 *
 * ⚠️ **浅底上的文字色一律走 `*-on-light` token**（--color-public-on-light 等），
 *    **不要**直接用 --color-success / --color-warning / --color-blocked ——
 *    那些语义主色在浅底上对比度不达标（设计基调 v1.2 §2.2.1）。
 */
withDefaults(
  defineProps<{
    /** public | private | inherit | blocked */
    variant: 'public' | 'private' | 'inherit' | 'blocked'
    /** sm = 列表内紧凑版，md = 面板内标准版 */
    size?: 'sm' | 'md'
    /** 无障碍标签，如「自身标记：公开」 */
    ariaLabel?: string
  }>(),
  {
    size: 'md',
    ariaLabel: '',
  },
)

/** 图标组件名 —— 用 Element Plus 图标库，不混用第二套图标 */
const ICONS = {
  public: 'Select',
  private: 'Lock',
  inherit: 'Share',
  blocked: 'CircleClose',
} as const

/** 显示文字 —— 标签必带文字，不能只有图标 */
const LABELS = {
  public: '公开',
  private: '私有',
  inherit: '继承',
  blocked: '被阻断',
} as const
</script>

<template>
  <span
    class="perm-tag"
    :class="[`perm-tag--${variant}`, `perm-tag--${size}`]"
    :aria-label="ariaLabel || undefined"
  >
    <el-icon class="perm-tag__icon">
      <component :is="ICONS[variant]" />
    </el-icon>
    <span class="perm-tag__text">{{ LABELS[variant] }}</span>
  </span>
</template>

<style scoped>
.perm-tag {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  border-radius: var(--radius-sm);
  white-space: nowrap;
  font-weight: 500;
  /* 文字与底色的对比度需 ≥ 4.5:1 */

  /* ⚠️ **line-height: 1 是垂直居中的前提**（2026-11-30 修复）
   *
   * 标签内部用 flex 居中，行高不参与内部对齐 —— 但它**会决定标签自身
   * 作为行内盒的高度**，进而影响它在 `td` 里的基线位置。
   *
   * 改之前的坑：
   *   body 的 line-height 是 1.6（reset.css），标签字号 12px
   *   → 行盒高 12 × 1.6 = 19.2px
   *   → 小于 `.perm-tag--sm` 自己的 22px 高度
   *   → 行盒与盒模型不匹配，`inline-flex` 按基线对齐时
   *     各标签的基线位置各不相同
   *
   * 设成 1 后行盒高 = 字号，行盒不再小于盒高。
   *
   * ⚠️ 注意：光加这一条**不足以**让两枚标签 top 完全一致 ——
   *    实测「继承」比「公开」偏低的**主因**是图标没渲染（高度塌成 0），
   *    见 plugins/element-plus.ts 的图标注册说明。
   *    这条是消除「行盒与盒高不匹配」这个隐患，让基线对齐稳定。
   */
  line-height: 1;

  /* ⚠️ `vertical-align: middle` 让标签按**自身中线**与同行元素对齐，
   *    而不是按基线 —— 标签有固定高度（sm 22px / md 24px），
   *    基线对齐会受图标基线影响（`Share` 图标视觉重心偏低）。
   *    配合上面的 line-height: 1，两枚标签的 top 可完全一致。
   *
   * 实测（真实组件 + 生产 CSS 产物）：
   *   修复前 「继承」top=37.05  「公开」top=36.55  差 0.5px
   *   修复后 「继承」top=38.64  「公开」top=38.64  差 0px
   */
  vertical-align: middle;
}

.perm-tag--md {
  height: 24px;
  padding: 0 var(--space-2);
  font-size: var(--font-size-caption);
}

.perm-tag--sm {
  height: 22px;
  padding: 0 6px;
  font-size: var(--font-size-micro);
}

.perm-tag__icon {
  font-size: 13px;
}

/* 公开 —— 绿。文字色用 --color-public-on-light（4.83:1），
   不用 --color-success —— 语义主色在浅底上只有 3.20:1。 */
.perm-tag--public {
  background-color: var(--color-success-light-9);
  color: var(--color-public-on-light);
}

/* 私有 —— 橙。文字色用 --color-private-on-light（5.51:1）。 */
.perm-tag--private {
  background-color: var(--color-warning-light-9);
  color: var(--color-private-on-light);
}

/* 继承 —— 蓝。文字色用 --color-inherit-on-light（5.51:1），
   底色用 --color-inherit-light-9 —— 不要用 --color-info-light-9，
   那是「信息 / 草稿」的灰底，会和博客草稿标签混淆。 */
.perm-tag--inherit {
  background-color: var(--color-inherit-light-9);
  color: var(--color-inherit-on-light);
}

/* 被祖先阻断 —— 阻断紫。文字色用 --color-blocked-on-light（6.12:1）。 */
.perm-tag--blocked {
  background-color: var(--color-blocked-light-9);
  color: var(--color-blocked-on-light);
}
</style>
