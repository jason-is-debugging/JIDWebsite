<script setup lang="ts">
import { onMounted } from 'vue'
import FrontNav from '@/components/layout/FrontNav.vue'
import FrontFooter from '@/components/layout/FrontFooter.vue'
import { useSiteConfigStore } from '@/stores/siteConfig'
import { useSetupStore } from '@/stores/setup'

/**
 * 前台骨架：顶栏 + 内容区 + 页脚
 * 所有访客页面共享这一套结构
 */

const siteConfigStore = useSiteConfigStore()
const setupStore = useSetupStore()

onMounted(() => {
  // 两个 store 的加载都是幂等的，重复触发不会多打接口
  void siteConfigStore.loadPublished()
  void setupStore.check()
})
</script>

<template>
  <div class="front-shell front-scope">
    <FrontNav />
    <main class="front-main">
      <RouterView />
    </main>
    <FrontFooter v-if="siteConfigStore.config" :config="siteConfigStore.config" />
  </div>
</template>
