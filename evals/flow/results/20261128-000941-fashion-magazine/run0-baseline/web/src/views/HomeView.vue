<script setup lang="ts">
import { computed } from 'vue'
import ArticleCard from '../components/ArticleCard.vue'
import { articles, pickFeatured, publishedArticles } from '../lib/articles'
import { useNow } from '../lib/useNow'

const now = useNow()
const list = computed(() => publishedArticles(articles, now.value))
const featured = computed(() => pickFeatured(articles, now.value))
</script>

<template>
  <section v-if="featured" class="featured" data-testid="featured-article">
    <p class="section-label">PICK UP</p>
    <ArticleCard :article="featured" large />
  </section>
  <section>
    <h1 class="section-title">新着記事</h1>
    <p v-if="!list.length" class="empty">まだ記事がありません。</p>
    <div class="grid">
      <div v-for="a in list" :key="a.id" data-testid="article-card">
        <ArticleCard :article="a" />
      </div>
    </div>
  </section>
</template>
