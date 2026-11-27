<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { resolveNow } from './clock/now'

const route = useRoute()
// 画面を開いたとき、または移ったときに、今を読む
const now = computed(() => (route.fullPath, resolveNow(route.query.now, new Date())))
</script>

<template>
  <header class="site-header">
    <p class="site-header__name">こむぎ堂</p>
    <nav class="site-nav" aria-label="メニュー">
      <router-link to="/" data-testid="nav-home">トップ</router-link>
      <router-link to="/products" data-testid="nav-products">商品</router-link>
      <router-link to="/shop" data-testid="nav-shop">店舗案内</router-link>
      <router-link to="/contact" data-testid="nav-contact">お問い合わせ</router-link>
    </nav>
  </header>
  <main>
    <router-view v-slot="{ Component }">
      <component :is="Component" :now="now" />
    </router-view>
  </main>
</template>
