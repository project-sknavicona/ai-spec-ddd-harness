<script setup lang="ts">
import { SHOP } from './lib/shop'
</script>

<template>
  <div class="page">
    <header class="site-header">
      <RouterLink to="/" class="brand" aria-label="こむぎ堂 トップへ">
        <span class="brand-mark" aria-hidden="true">🌾</span>
        <span class="brand-name">こむぎ堂</span>
      </RouterLink>
      <nav class="nav" aria-label="メインメニュー">
        <RouterLink to="/" data-testid="nav-home">ホーム</RouterLink>
        <RouterLink to="/products" data-testid="nav-products">商品</RouterLink>
        <RouterLink to="/shop" data-testid="nav-shop">店舗案内</RouterLink>
        <RouterLink to="/contact" data-testid="nav-contact">お問い合わせ</RouterLink>
      </nav>
    </header>
    <main class="main">
      <RouterView />
    </main>
    <footer class="site-footer">
      <p class="footer-name">町のパン屋 こむぎ堂</p>
      <p>{{ SHOP.address }}　TEL {{ SHOP.phone }}</p>
      <p class="small">持ち帰り専用です（店内でお召し上がりいただく席はありません）</p>
    </footer>
  </div>
</template>
