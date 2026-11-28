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

/* 公开 —— 绿 */
.perm-tag--public {
  background-color: var(--color-success-light-9);
  /* ⚠️ 文字色用 UI 设计指定的值，**不用** --color-success ——
     设计稿 §十.2 明确给了 `#529b2e` 并验证过对比度 ≥ 4.5:1
     （浅底上的文字色要比主色深一档）。 */
  color: #529b2e;
}

/* 私有 —— 橙 */
.perm-tag--private {
  background-color: var(--color-warning-light-9);
  color: #b88230;
}

/* 继承 —— 蓝灰 */
.perm-tag--inherit {
  background-color: var(--color-info-light-9);
  color: #73767a;
}

/* 被祖先阻断 —— 阻断紫 */
.perm-tag--blocked {
  background-color: var(--color-blocked-light-9);
  color: var(--color-blocked);
}
</style>
