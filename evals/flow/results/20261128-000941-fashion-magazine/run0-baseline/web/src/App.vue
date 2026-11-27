<script setup lang="ts">
import { CATEGORIES } from './lib/articles'
</script>

<template>
  <header class="site-header">
    <RouterLink to="/" class="logo" data-testid="nav-home">MODE NOTE</RouterLink>
    <nav class="category-nav" aria-label="カテゴリ">
      <RouterLink v-for="(label, key) in CATEGORIES" :key="key" :to="`/category/${key}`">
        {{ label }}
      </RouterLink>
    </nav>
  </header>
  <main class="page">
    <RouterView />
  </main>
  <footer class="site-footer">© MODE NOTE</footer>
</template>
