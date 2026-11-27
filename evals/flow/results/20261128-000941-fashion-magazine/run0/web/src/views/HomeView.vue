<script setup lang="ts">
import { computed } from 'vue'
import ArticleCard from '../components/ArticleCard.vue'
import { publishedArticles, pickFeatured } from '../domain/selection'
import { useReading } from '../composables'

const { articles, now } = useReading()
const list = computed(() => publishedArticles(articles, now.value))
const featured = computed(() => pickFeatured(articles, now.value))
</script>

<template>
  <div>
    <section v-if="featured" class="featured" data-testid="featured-article" aria-label="ピックアップ">
      <p class="kicker">ピックアップ</p>
      <ArticleCard :article="featured" large />
    </section>
    <section class="list" aria-label="新着の記事">
      <h2 class="section-title">新着の記事</h2>
      <p v-if="list.length === 0" class="empty">記事は、まだありません。</p>
      <div v-for="a in list" :key="a.id" data-testid="article-card"><ArticleCard :article="a" /></div>
    </section>
  </div>
</template>
