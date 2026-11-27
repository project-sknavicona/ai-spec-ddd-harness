<script setup lang="ts">
const links = [
  { to: '/', label: 'ホーム', id: 'nav-home' },
  { to: '/products', label: '商品', id: 'nav-products' },
  { to: '/shop', label: '店舗案内', id: 'nav-shop' },
  { to: '/contact', label: 'お問い合わせ', id: 'nav-contact' },
]
</script>

<template>
  <header class="site-header">
    <div class="wrap header-inner">
      <RouterLink to="/" class="brand" aria-label="こむぎ堂 ホームへ">
        <svg class="brand-mark" viewBox="0 0 32 32" aria-hidden="true">
          <path d="M16 29V9" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
          <path
            d="M16 9c-3-1-4-4-4-6 3 0 5 2 4 6Zm0 0c3-1 4-4 4-6-3 0-5 2-4 6Zm0 7c-3-1-5-4-5-6 3 0 5 2 5 6Zm0 0c3-1 5-4 5-6-3 0-5 2-5 6Zm0 7c-3-1-5-4-5-6 3 0 5 2 5 6Zm0 0c3-1 5-4 5-6-3 0-5 2-5 6Z"
            fill="currentColor"
          />
        </svg>
        <span class="brand-name">こむぎ堂</span>
      </RouterLink>
      <nav class="nav" aria-label="メインメニュー">
        <RouterLink v-for="l in links" :key="l.id" :to="l.to" :data-testid="l.id" class="nav-link">
          {{ l.label }}
        </RouterLink>
      </nav>
    </div>
  </header>
  <main class="wrap main">
    <RouterView />
  </main>
  <footer class="site-footer">
    <div class="wrap">
      <p class="footer-name">こむぎ堂</p>
      <p>架空県こむぎ市中央 1-2-3 ／ 電話 000-0000-0000</p>
      <p class="small">お持ち帰り専用のパン屋です。</p>
    </div>
  </footer>
</template>
