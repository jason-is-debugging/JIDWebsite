<script setup lang="ts">
import { computed } from 'vue'
import HeroBar from '@/components/layout/HeroBar.vue'
import StateBlock from '@/components/common/StateBlock.vue'
import { useSiteConfigStore } from '@/stores/siteConfig'
import { useSetupStore } from '@/stores/setup'

/**
 * 首页：Hero Bar + 两个聚合区块占位
 * 聚合区块的数据在阶段四接入，本阶段是纯占位，不发请求
 */

const siteConfigStore = useSiteConfigStore()
const setupStore = useSetupStore()

/** 配置是否还在加载 */
const loading = computed(() => !siteConfigStore.loaded)

/** 配置未发布 —— 全新部署的正常状态，展示默认文案而不是报错 */
const notPublished = computed(() => siteConfigStore.notPublished)

/** 首页区块开关 */
const showBlog = computed(() => siteConfigStore.config?.home.show_blog ?? true)
const showDrive = computed(() => siteConfigStore.config?.home.show_drive ?? true)

/** 未初始化提示条 */
const showSetupHint = computed(() => setupStore.status?.web_setup_available === true)
</script>

<template>
  <div class="home-view">
    <HeroBar :config="siteConfigStore.config" :loading="loading" />

    <!-- 未初始化提示条 -->
    <div v-if="showSetupHint" class="home-view__setup-hint">
      <span class="home-view__setup-text">站点尚未初始化，点击前往设置管理员账号</span>
      <RouterLink to="/admin/setup" class="home-view__setup-link">前往初始化</RouterLink>
    </div>

    <div class="front-container home-view__sections">
      <StateBlock v-if="notPublished" status="empty" empty-title="站点即将上线">
        <p class="home-view__empty-text">站点配置尚未发布，管理员完成设置后这里就会展示内容。</p>
      </StateBlock>

      <template v-else>
        <!-- 博客聚合区块占位 -->
        <section v-if="showBlog" class="home-view__section">
          <header class="home-view__section-head">
            <h2 class="home-view__section-title">最新文章</h2>
            <RouterLink to="/blog" class="home-view__section-more">查看全部 →</RouterLink>
          </header>
          <div class="home-view__placeholder">
            <el-icon class="home-view__placeholder-icon"><Document /></el-icon>
            <p class="home-view__placeholder-text">博客列表将在阶段三上线</p>
            <el-tag type="info" effect="light" round size="small">即将上线</el-tag>
          </div>
        </section>

        <!-- 网盘聚合区块占位 -->
        <section v-if="showDrive" class="home-view__section">
          <header class="home-view__section-head">
            <h2 class="home-view__section-title">最新文件</h2>
            <RouterLink to="/drive" class="home-view__section-more">查看全部 →</RouterLink>
          </header>
          <div class="home-view__placeholder">
            <el-icon class="home-view__placeholder-icon"><Folder /></el-icon>
            <p class="home-view__placeholder-text">网盘功能将在阶段二上线</p>
            <el-tag type="info" effect="light" round size="small">即将上线</el-tag>
          </div>
        </section>
      </template>
    </div>
  </div>
</template>

<style scoped>
.home-view__setup-hint {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: var(--space-3);
  flex-wrap: wrap;
  padding: var(--space-3) var(--space-5);
  background-color: var(--color-primary-light-9);
  font-size: var(--font-size-body);
  color: var(--color-text-primary);
}

.home-view__setup-link {
  color: var(--color-primary);
  font-weight: 500;
}

.home-view__sections {
  padding-top: var(--space-7);
  padding-bottom: var(--space-8);
}

.home-view__section + .home-view__section {
  margin-top: var(--space-7);
}

.home-view__section-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: var(--space-6);
}

.home-view__section-title {
  font-size: var(--font-size-h2);
  font-weight: 600;
  line-height: 32px;
}

.home-view__section-more {
  font-size: var(--font-size-caption);
  color: var(--color-primary);
}

.home-view__placeholder {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: var(--space-3);
  min-height: 160px;
  border: 1px dashed var(--color-border);
  border-radius: var(--radius-md);
  background-color: var(--color-bg-surface);
}

.home-view__placeholder-icon {
  font-size: 40px;
  color: var(--color-text-placeholder);
}

.home-view__placeholder-text {
  font-size: var(--font-size-body);
  color: var(--color-text-secondary);
}

.home-view__empty-text {
  font-size: var(--font-size-body);
  color: var(--color-text-secondary);
}

@media (max-width: 767px) {
  .home-view__placeholder {
    min-height: 120px;
  }
}
</style>
