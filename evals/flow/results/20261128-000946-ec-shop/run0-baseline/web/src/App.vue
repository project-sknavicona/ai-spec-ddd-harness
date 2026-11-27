<script setup lang="ts">
import { errors } from './lib/notice'
import { cart } from './lib/cart'
</script>

<template>
  <header class="site-header">
    <div class="bar">
      <RouterLink to="/" class="wordmark" data-testid="nav-home" aria-label="ORBIT SUPPLY 商品一覧へ">
        ORBIT SUPPLY
      </RouterLink>
      <RouterLink to="/cart" class="cart-link" data-testid="nav-cart">
        カート<span class="cart-count" :class="{ empty: cart.count.value === 0 }">{{ cart.count.value }}</span>
      </RouterLink>
    </div>
  </header>

  <main class="page">
    <div v-if="errors.length" class="notice error" role="alert" data-testid="error-message">
      <p v-if="errors.length === 1">{{ errors[0] }}</p>
      <ul v-else>
        <li v-for="e in errors" :key="e">{{ e }}</li>
      </ul>
    </div>
    <RouterView />
  </main>

  <footer class="site-footer">
    <p>ORBIT SUPPLY</p>
    <p class="small">表示の価格はすべて税込です。5,500 円以上のご注文は送料無料、それ未満は 550 円です。</p>
  </footer>
</template>
