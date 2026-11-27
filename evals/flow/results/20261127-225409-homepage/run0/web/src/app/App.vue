<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { parseNow } from './clock'

// 確認用の now は、画面を移っても引き継ぐ。形が正しく存在する日時だけで、公開用のビルドでは使わない
const props = withDefaults(defineProps<{ devMode?: boolean }>(), { devMode: import.meta.env.DEV })
const route = useRoute()
const query = computed(() => {
  const now = props.devMode ? parseNow(route.query.now) : null
  return now ? { now } : {}
})

const items = [
  { id: 'nav-home', path: '/', label: 'トップ' },
  { id: 'nav-products', path: '/products', label: '商品' },
  { id: 'nav-shop', path: '/shop', label: '店舗案内' },
  { id: 'nav-contact', path: '/contact', label: 'お問い合わせ' },
]
</script>

<template>
  <div class="page">
    <nav class="nav" aria-label="メニュー">
      <router-link
        v-for="item in items"
        :key="item.id"
        :to="{ path: item.path, query }"
        :data-testid="item.id"
        class="nav-link"
        exact-active-class="is-current"
      >{{ item.label }}</router-link>
    </nav>
    <router-view />
  </div>
</template>
