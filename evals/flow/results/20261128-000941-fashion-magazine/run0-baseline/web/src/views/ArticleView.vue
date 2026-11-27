<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import NotFoundView from './NotFoundView.vue'
import {
  articles,
  CATEGORIES,
  CREDIT_LABELS,
  findPublished,
  formatDate,
  formatPrice,
} from '../lib/articles'
import { useNow } from '../lib/useNow'

const route = useRoute()
const now = useNow()
const article = computed(() => findPublished(articles, String(route.params.id), now.value))
// 会員限定の記事は、最初の 1 段落だけを出す（残りは HTML にも入れない）
const paragraphs = computed(() => {
  const a = article.value
  if (!a) return []
  return a.members_only ? a.body.slice(0, 1) : a.body
})
const credits = computed(() =>
  Object.entries(article.value?.credits ?? {}).map(
    ([k, v]) => `${CREDIT_LABELS[k] ?? k}：${v}`,
  ),
)
</script>

<template>
  <NotFoundView v-if="!article" message="この記事は見つかりませんでした。" />
  <article v-else class="article">
    <p class="meta">
      <RouterLink :to="`/category/${article.category}`" class="cat">{{
        CATEGORIES[article.category] ?? article.category
      }}</RouterLink>
      <span v-if="article.sponsored" class="pr" data-testid="article-pr">PR</span>
      <span v-if="article.sponsored" class="sponsor" data-testid="article-sponsor">{{
        article.sponsor
      }}</span>
      <span v-if="article.members_only" class="members-badge">会員限定</span>
    </p>
    <h1 class="article-title" data-testid="article-title">{{ article.title }}</h1>
    <time class="date">{{ formatDate(article.published_at) }}</time>
    <p class="lead">{{ article.lead }}</p>

    <div class="article-body" data-testid="article-body">
      <p v-for="(p, i) in paragraphs" :key="i">{{ p }}</p>
    </div>

    <div v-if="article.members_only" class="members-gate" data-testid="members-gate">
      <strong>この記事の続きは、会員限定です。</strong>
      <span>会員の方は、ログインのうえ、続きをお読みください。</span>
    </div>

    <section v-if="article.items.length" class="items">
      <h2 class="section-label">ITEM</h2>
      <ul>
        <li v-for="item in article.items" :key="item.name" data-testid="item">
          <span class="brand">{{ item.brand }}</span>
          <span class="item-name" data-testid="item-name">{{ item.name }}</span>
          <span class="item-price" data-testid="item-price">{{ formatPrice(item.price) }}</span>
        </li>
      </ul>
    </section>

    <p class="credit" data-testid="article-credit">{{ credits.join(' / ') }}</p>
  </article>
</template>
