<script setup lang="ts">
import { computed } from 'vue'
import { useRoute, RouterLink } from 'vue-router'
import ArticleCard from '../components/ArticleCard.vue'
import NotFoundView from './NotFoundView.vue'
import { CATEGORY_LABELS, isCategory } from '../domain/article'
import { articlesInCategory } from '../domain/selection'
import { useReading } from '../composables'

const route = useRoute()
const { articles, now } = useReading()
const category = computed(() => String(route.params.category))
const valid = computed(() => isCategory(category.value))
const list = computed(() => articlesInCategory(articles, category.value, now.value))
const label = computed(() => (isCategory(category.value) ? CATEGORY_LABELS[category.value] : ''))
</script>

<template>
  <NotFoundView v-if="!valid" />
  <section v-else class="list" :aria-label="label">
    <h1 class="section-title">{{ label }}</h1>
    <div v-if="list.length === 0" class="empty">
      <p>このカテゴリの記事は、まだありません。</p>
      <p><RouterLink to="/">トップへ戻る</RouterLink></p>
    </div>
    <div v-for="a in list" :key="a.id" data-testid="article-card"><ArticleCard :article="a" /></div>
  </section>
</template>
