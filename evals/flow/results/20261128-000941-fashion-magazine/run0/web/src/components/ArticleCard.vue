<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink } from 'vue-router'
import type { Article } from '../domain/article'
import { CATEGORY_LABELS, isCategory } from '../domain/article'
import { formatDate } from '../domain/format'

const props = defineProps<{ article: Article; large?: boolean }>()
const label = computed(() =>
  isCategory(props.article.category) ? CATEGORY_LABELS[props.article.category] : props.article.category,
)
</script>

<template>
  <article class="card" :class="{ large }">
    <p class="meta">
      <span v-if="article.sponsored" class="pr" data-testid="article-pr">PR</span>
      <span v-if="article.members_only" class="members-mark">会員限定</span>
      <span class="category">{{ label }}</span>
      <time :datetime="article.published_at">{{ formatDate(article.published_at) }}</time>
    </p>
    <h2 class="card-title">
      <RouterLink :to="`/articles/${article.id}`" data-testid="article-card-title">{{ article.title }}</RouterLink>
    </h2>
    <p class="lead">{{ article.lead }}</p>
  </article>
</template>
