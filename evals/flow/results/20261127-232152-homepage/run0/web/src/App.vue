<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink, RouterView, useRoute } from 'vue-router'
import { nowOverride } from './shell/clock'

const route = useRoute()
// 確認のための約束：?now= は、画面を移っても引き継ぐ
const keep = computed(() => {
  const now = nowOverride(route.query)
  return now ? { now } : {}
})
const links = [
  { to: '/', label: 'ホーム', id: 'nav-home' },
  { to: '/products', label: '商品', id: 'nav-products' },
  { to: '/shop', label: '店舗案内', id: 'nav-shop' },
  { to: '/contact', label: 'お問い合わせ', id: 'nav-contact' },
]
</script>

<template>
  <div class="frame">
    <header class="site-head">
      <RouterLink class="brand" :to="{ path: '/', query: keep }">
        <svg class="brand-mark" viewBox="0 0 40 40" width="30" height="30" aria-hidden="true"><circle cx="20" cy="20" r="19" fill="#b5651d" /><path d="M20 33 V12" stroke="#fff" stroke-width="2" fill="none" /><g fill="#fff"><ellipse cx="15" cy="16" rx="3.4" ry="6" transform="rotate(-25 15 16)" /><ellipse cx="25" cy="16" rx="3.4" ry="6" transform="rotate(25 25 16)" /><ellipse cx="15" cy="25" rx="3.4" ry="6" transform="rotate(-25 15 25)" /><ellipse cx="25" cy="25" rx="3.4" ry="6" transform="rotate(25 25 25)" /><ellipse cx="20" cy="9" rx="3" ry="5.5" /></g></svg>
        <span class="brand-name">こむぎ堂</span>
        <span class="brand-sub">町のパン屋</span>
      </RouterLink>
      <nav class="nav" aria-label="メインメニュー">
        <RouterLink v-for="l in links" :key="l.id" :data-testid="l.id" :to="{ path: l.to, query: keep }">{{ l.label }}</RouterLink>
      </nav>
    </header>
    <main class="main"><RouterView /></main>
    <footer class="site-foot"><p class="foot-name">こむぎ堂　町のパン屋</p>
    <nav class="foot-nav" aria-label="フッターメニュー"><RouterLink v-for="l in links" :key="l.id" :to="{ path: l.to, query: keep }">{{ l.label }}</RouterLink></nav><p>© こむぎ堂</p></footer>
  </div>
</template>

<style scoped>
.frame { min-height: 100vh; display: flex; flex-direction: column; }
.site-head { background: var(--card); border-bottom: 3px solid var(--accent); padding: .9rem 1rem .6rem; }
.brand { display: flex; align-items: baseline; gap: .5rem; text-decoration: none; max-width: 960px; margin: 0 auto; }
.brand-mark { align-self: center; flex: 0 0 auto; }
.brand-name { font-family: var(--font-serif); font-size: 1.6rem; font-weight: 700; color: var(--brown); }
.brand-sub { color: var(--ink-soft); font-size: .85rem; }
.nav { display: flex; gap: .25rem; max-width: 960px; margin: .5rem auto 0; }
.nav a { flex: 1 1 0; display: flex; align-items: center; justify-content: center; min-height: 44px; padding: 0 .4rem; border-radius: 999px; text-decoration: none; color: var(--ink-soft); font-size: .9rem; white-space: nowrap; }
@media (min-width: 640px) { .nav { gap: .5rem; } .nav a { flex: 0 0 auto; padding: 0 1rem; font-size: .95rem; } }
.nav a.router-link-exact-active { background: var(--accent); color: #fff; font-weight: 700; }
.nav a:not(.router-link-exact-active):hover { background: var(--line); }
.main { flex: 1; width: 100%; max-width: 960px; margin: 0 auto; padding: 1.75rem 1rem 3rem; }
.site-foot { text-align: center; color: var(--ink-soft); font-size: .875rem; padding: 1.5rem 1rem; border-top: 1px solid var(--line); background: var(--card); }
.site-foot p { margin: 0; }
.foot-nav { display: flex; flex-wrap: wrap; justify-content: center; gap: .25rem 1rem; margin: .5rem 0 .75rem; }
.foot-nav a { color: var(--ink-soft); padding: .25rem 0; }
.foot-name { font-family: var(--font-serif); color: var(--brown); font-weight: 700; margin-bottom: .25rem !important; }
</style>
