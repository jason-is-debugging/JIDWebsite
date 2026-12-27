<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import HeroBar from '@/components/layout/HeroBar.vue'
import StateBlock from '@/components/common/StateBlock.vue'
import HomeBlogBlock from '@/components/front/HomeBlogBlock.vue'
import HomeDriveBlock from '@/components/front/HomeDriveBlock.vue'
import { getHomeLatestArticles, getHomeLatestFiles } from '@/api/phaseFour'
import { useSiteConfigStore } from '@/stores/siteConfig'
import { useSetupStore } from '@/stores/setup'
import type { Article } from '@/types/blog'
import type { PublicDriveNode } from '@/types/drive'

/**
 * 首页聚合（H-01..H-05）
 *
 * ⚠️ **两个区块独立请求、独立失败隔离**：各自 try/catch 与 loading，
 *    一个接口挂了另一个照常显示，且不抛未捕获异常。
 * ⚠️ 条数与显隐读已发布站点配置；条数由服务端按配置裁剪，前端不二次截断。
 */

const router = useRouter()
const siteConfigStore = useSiteConfigStore()
const setupStore = useSetupStore()

const loading = computed(() => !siteConfigStore.loaded)
const notPublished = computed(() => siteConfigStore.notPublished)
const showBlog = computed(() => siteConfigStore.config?.home.showBlog ?? true)
const showDrive = computed(() => siteConfigStore.config?.home.showDrive ?? true)
const showSetupHint = computed(() => setupStore.showSetupEntry)

const blogItems = ref<Article[]>([])
const blogLoading = ref(false)
const blogError = ref<string | null>(null)

const driveItems = ref<PublicDriveNode[]>([])
const driveLoading = ref(false)
const driveError = ref<string | null>(null)

/** 两处独立加载 —— 各自吞掉自己的异常，互不影响 */
async function loadBlog(): Promise<void> {
  blogLoading.value = true
  blogError.value = null
  try {
    blogItems.value = (await getHomeLatestArticles()).items
  } catch {
    blogItems.value = []
    blogError.value = '最新文章暂时无法加载，请稍后重试'
  } finally {
    blogLoading.value = false
  }
}

async function loadDrive(): Promise<void> {
  driveLoading.value = true
  driveError.value = null
  try {
    driveItems.value = (await getHomeLatestFiles()).items
  } catch {
    driveItems.value = []
    driveError.value = '最新文件暂时无法加载，请稍后重试'
  } finally {
    driveLoading.value = false
  }
}

/** 点击最新文件 → 跳到网盘页对应目录并高亮（H-05） */
function handleOpenFile(file: PublicDriveNode): void {
  void router.push({
    name: 'front-drive',
    query: { dir: String(file.parentId ?? 1), highlight: String(file.id) },
  })
}

onMounted(() => {
  void loadBlog()
  if (showDrive.value) void loadDrive()
})
</script>

<template>
  <div class="home-view">
    <HeroBar :config="siteConfigStore.config" :loading="loading" />

    <div v-if="showSetupHint" class="home-view__setup-hint">
      <span class="home-view__setup-text">站点尚未初始化，点击前往设置管理员账号</span>
      <RouterLink to="/admin/setup" class="home-view__setup-link">前往初始化</RouterLink>
    </div>

    <div class="front-container home-view__sections">
      <StateBlock v-if="notPublished" status="empty" empty-title="站点即将上线">
        <p class="home-view__empty-text">站点配置尚未发布，管理员完成设置后这里就会展示内容。</p>
      </StateBlock>

      <template v-else>
        <section v-if="showBlog" class="home-view__section">
          <header class="home-view__section-head">
            <h2 class="home-view__section-title">最新文章</h2>
            <RouterLink to="/blog" class="home-view__section-more">查看全部 →</RouterLink>
          </header>
          <HomeBlogBlock
            :items="blogItems"
            :loading="blogLoading"
            :error-message="blogError"
            @retry="loadBlog"
          />
        </section>

        <section v-if="showDrive" class="home-view__section">
          <header class="home-view__section-head">
            <h2 class="home-view__section-title">最新文件</h2>
            <RouterLink to="/drive" class="home-view__section-more">查看全部 →</RouterLink>
          </header>
          <HomeDriveBlock
            :items="driveItems"
            :loading="driveLoading"
            :error-message="driveError"
            @open="handleOpenFile"
            @retry="loadDrive"
          />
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

.home-view__empty-text {
  font-size: var(--font-size-body);
  color: var(--color-text-secondary);
}
</style>
