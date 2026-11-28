<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import HeroBar from '@/components/layout/HeroBar.vue'
import StateBlock from '@/components/common/StateBlock.vue'
import HomeDriveBlock from '@/components/front/HomeDriveBlock.vue'
import { getPublicChildren } from '@/api/drive'
import { useSiteConfigStore } from '@/stores/siteConfig'
import { useSetupStore } from '@/stores/setup'
import type { PublicDriveNode } from '@/types/drive'
import { DRIVE_ROOT_ID as ROOT_ID } from '@/utils/driveConstants'

/**
 * 首页：Hero Bar + 两个聚合区块
 *
 * 网盘区块接**真实接口**（访客公开接口，零额外鉴权成本）——
 * 阶段二已经把访客接口做完了，首页复用不增加任何接口开销。
 *
 * ⚠️ **网盘区块加载失败必须静默** —— 它挂了不该影响首页其余部分。
 */

const siteConfigStore = useSiteConfigStore()
const setupStore = useSetupStore()

/** 配置是否还在加载 */
const loading = computed(() => !siteConfigStore.loaded)

/** 配置未发布 —— 全新部署的正常状态，展示默认文案而不是报错 */
const notPublished = computed(() => siteConfigStore.notPublished)

/** 首页区块开关 */
const showBlog = computed(() => siteConfigStore.config?.home.showBlog ?? true)
const showDrive = computed(() => siteConfigStore.config?.home.showDrive ?? true)

/** 未初始化提示条 */
const showSetupHint = computed(() => setupStore.showSetupEntry)

/** 根节点 ID —— 契约 §2.2 固定为 1 */

/** 首页网盘预览数据 */
const driveItems = ref<PublicDriveNode[]>([])
const driveLoading = ref(false)

/** 加载网盘预览 —— 失败静默 */
async function loadDrivePreview(): Promise<void> {
  driveLoading.value = true
  try {
    const res = await getPublicChildren(ROOT_ID)
    driveItems.value = res.items
  } catch {
    // 静默失败：首页的网盘区块不可用不该影响首页
    driveItems.value = []
  } finally {
    driveLoading.value = false
  }
}

onMounted(() => {
  void loadDrivePreview()
})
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

        <!-- 网盘聚合区块 —— 接真实接口 -->
        <section v-if="showDrive" class="home-view__section">
          <header class="home-view__section-head">
            <h2 class="home-view__section-title">最新文件</h2>
            <RouterLink to="/drive" class="home-view__section-more">查看全部 →</RouterLink>
          </header>
          <HomeDriveBlock :items="driveItems" :loading="driveLoading" />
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
