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
