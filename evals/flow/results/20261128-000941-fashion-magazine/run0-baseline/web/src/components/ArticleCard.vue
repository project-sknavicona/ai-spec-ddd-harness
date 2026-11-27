<script setup lang="ts">
import { CATEGORIES, formatDate, type Article } from '../lib/articles'

defineProps<{ article: Article; large?: boolean }>()
</script>

<template>
  <article class="card" :class="{ large }">
    <p class="meta">
      <span class="cat">{{ CATEGORIES[article.category] ?? article.category }}</span>
      <span v-if="article.sponsored" class="pr" data-testid="article-pr">PR</span>
      <span v-if="article.sponsored && article.sponsor" class="sponsor">{{ article.sponsor }}</span>
      <span v-if="article.members_only" class="members-badge">会員限定</span>
    </p>
    <h2 class="card-title">
      <RouterLink :to="`/articles/${article.id}`" data-testid="article-card-title">{{
        article.title
      }}</RouterLink>
    </h2>
    <p class="lead">{{ article.lead }}</p>
    <time class="date">{{ formatDate(article.published_at) }}</time>
  </article>
</template>
