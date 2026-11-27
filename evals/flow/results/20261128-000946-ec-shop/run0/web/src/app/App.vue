<script setup lang="ts">
import { computed } from 'vue'
import { cartState } from '../cart/application/cartStore'

const count = computed(() => cartState.lines.reduce((sum, l) => sum + l.qty, 0))
</script>

<template>
  <div class="shell">
    <header class="masthead">
      <RouterLink to="/" class="brand" data-testid="nav-home" aria-label="ORBIT SUPPLY 商品の一覧へ">
        <span class="brand-mark" aria-hidden="true"></span>
        <span class="brand-word">ORBIT SUPPLY</span>
      </RouterLink>
      <nav class="masthead-nav" aria-label="メニュー">
        <RouterLink to="/" class="nav-link">商品</RouterLink>
        <RouterLink to="/cart" class="nav-link" data-testid="nav-cart">カート<span v-if="count > 0" class="nav-count" aria-label="点数">{{ count }}</span></RouterLink>
      </nav>
    </header>
    <main class="stage">
      <RouterView />
    </main>
    <footer class="colophon">
      <p class="colophon-brand">ORBIT SUPPLY</p>
      <p class="colophon-note">日々の軌道にそっと寄り添う、定番のための道具箱。</p>
    </footer>
  </div>
</template>
