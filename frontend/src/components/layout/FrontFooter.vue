<script setup lang="ts">
import { computed } from 'vue'
import type { PublicSiteConfig } from '@/types/siteConfig'
import { currentYear, normalizeUrl } from '@/utils/format'
import { SOCIAL_LINK_KIND_ICONS } from '@/types/enums'

/**
 * 前台页脚：版权、备案号、社交链接
 * 任一配置项为空则该段不渲染，不留空位
 */

const props = defineProps<{
  config: PublicSiteConfig
}>()

/** 版权文案：配置为空时用自动值 */
const copyright = computed(() => {
  const custom = props.config.footer_copyright?.trim()
  if (custom) return custom
  return `© ${currentYear()} ${props.config.site_name}`
})

/** 社交链接按 sort_order 升序 */
const links = computed(() =>
  [...props.config.social_links].sort((a, b) => a.sort_order - b.sort_order),
)
</script>

<template>
  <footer class="front-footer">
    <div class="front-footer__inner">
      <span class="front-footer__copyright">{{ copyright }}</span>

      <a
        v-if="config.icp_number"
        class="front-footer__icp"
        href="https://beian.miit.gov.cn/"
        target="_blank"
        rel="noopener noreferrer"
      >
        {{ config.icp_number }}
      </a>

      <nav v-if="links.length > 0" class="front-footer__social" aria-label="社交链接">
        <a
          v-for="link in links"
          :key="link.name"
          class="front-footer__social-link"
          :href="normalizeUrl(link.url)"
          :title="link.name"
          target="_blank"
          rel="noopener noreferrer"
        >
          <el-icon>
            <component :is="SOCIAL_LINK_KIND_ICONS[link.kind]" />
          </el-icon>
          <span class="front-footer__social-name">{{ link.name }}</span>
        </a>
      </nav>
    </div>
  </footer>
</template>

<style scoped>
.front-footer {
  background-color: var(--color-bg-base);
  border-top: 1px solid var(--color-border-light);
}

.front-footer__inner {
  display: flex;
  align-items: center;
  justify-content: center;
  flex-wrap: wrap;
  gap: var(--space-4);
  width: 100%;
  max-width: var(--layout-content-max);
  margin: 0 auto;
  padding: var(--space-6) var(--space-5);
  font-size: var(--font-size-caption);
  color: var(--color-text-secondary);
}

.front-footer__copyright {
  color: var(--color-text-secondary);
}

.front-footer__icp {
  color: var(--color-text-secondary);
}

.front-footer__icp:hover {
  color: var(--color-primary);
}

.front-footer__social {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.front-footer__social-link {
  display: inline-flex;
  align-items: center;
  gap: var(--space-1);
  color: var(--color-text-secondary);
  transition: color var(--duration-fast) var(--ease-standard);
}

.front-footer__social-link:hover {
  color: var(--color-primary);
}

.front-footer__social-name {
  font-size: var(--font-size-caption);
}

@media (max-width: 767px) {
  .front-footer__inner {
    flex-direction: column;
    gap: var(--space-2);
    padding: var(--space-5) var(--space-4);
  }
}
</style>
