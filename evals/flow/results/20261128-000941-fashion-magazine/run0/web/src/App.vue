<script setup lang="ts">
import { provide } from 'vue'
import { RouterLink, RouterView } from 'vue-router'
import type { Article } from './domain/article'
import { CATEGORIES, CATEGORY_LABELS } from './domain/article'
import { articlesKey } from './context'

const props = defineProps<{ articles: readonly Article[] }>()
provide(articlesKey, props.articles)
</script>

<template>
  <div class="site">
    <header class="masthead">
      <RouterLink to="/" class="logo" data-testid="nav-home" aria-label="MODE NOTE トップへ">MODE NOTE</RouterLink>
      <nav class="categories" aria-label="カテゴリ">
        <RouterLink v-for="c in CATEGORIES" :key="c" :to="`/category/${c}`">{{ CATEGORY_LABELS[c] }}</RouterLink>
      </nav>
    </header>
    <main class="page"><RouterView /></main>
    <footer class="colophon">
      <nav class="colophon-links" aria-label="フッターのリンク">
        <RouterLink to="/">トップ</RouterLink>
        <RouterLink v-for="c in CATEGORIES" :key="c" :to="`/category/${c}`">{{ CATEGORY_LABELS[c] }}</RouterLink>
      </nav>
      © MODE NOTE
    </footer>
  </div>
</template>
