<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import ArticleCard from '../components/ArticleCard.vue'
import NotFoundView from './NotFoundView.vue'
import { articles, CATEGORIES, publishedArticles } from '../lib/articles'
import { useNow } from '../lib/useNow'

const route = useRoute()
const now = useNow()
const key = computed(() => String(route.params.category))
const label = computed(() =>
  Object.prototype.hasOwnProperty.call(CATEGORIES, key.value) ? CATEGORIES[key.value] : null,
)
const list = computed(() =>
  publishedArticles(articles, now.value).filter((a) => a.category === key.value),
)
</script>

<template>
  <NotFoundView v-if="!label" message="このカテゴリは見つかりませんでした。" />
  <section v-else>
    <h1 class="section-title">{{ label }}</h1>
    <p v-if="!list.length" class="empty">まだ記事がありません。</p>
    <div class="grid">
      <div v-for="a in list" :key="a.id" data-testid="article-card">
        <ArticleCard :article="a" />
      </div>
    </div>
  </section>
</template>
