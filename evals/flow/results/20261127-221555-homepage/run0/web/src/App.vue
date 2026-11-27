<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { carriedNow, resolveNow } from './app/now'

const props = withDefaults(defineProps<{ clock?: () => Date }>(), { clock: () => new Date() })
const route = useRoute()

const now = computed(() => resolveNow(route.query.now, props.clock))
// 送信した時点の日時を取るため、関数として渡す（お問い合わせの受付日）
const getNow = () => resolveNow(route.query.now, props.clock)

const link = (path: string) => {
  const n = carriedNow(route.query.now)
  return n ? { path, query: { now: n } } : { path }
}
</script>

<template>
  <header class="site-header">
    <p class="brand">こむぎ堂</p>
    <nav class="site-nav" aria-label="メニュー">
      <RouterLink data-testid="nav-home" :to="link('/')">トップ</RouterLink>
      <RouterLink data-testid="nav-products" :to="link('/products')">商品</RouterLink>
      <RouterLink data-testid="nav-shop" :to="link('/shop')">店舗案内</RouterLink>
      <RouterLink data-testid="nav-contact" :to="link('/contact')">お問い合わせ</RouterLink>
    </nav>
  </header>
  <RouterView v-slot="{ Component, route: r }">
    <component :is="Component" :now="r.path === '/contact' ? getNow : now" />
  </RouterView>
</template>
