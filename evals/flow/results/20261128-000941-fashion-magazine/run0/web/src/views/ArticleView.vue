<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import NotFoundView from './NotFoundView.vue'
import { CATEGORY_LABELS, isCategory } from '../domain/article'
import { findPublished } from '../domain/selection'
import { formatDate } from '../domain/format'
import { formatPrice, toPrice } from '../domain/price'
import { creditLines, needsMembersGate, visibleBody } from '../domain/visibility'
import { useReading } from '../composables'

const route = useRoute()
const { articles, now } = useReading()
const article = computed(() => findPublished(articles, String(route.params.id), now.value))
const label = computed(() =>
  article.value && isCategory(article.value.category) ? CATEGORY_LABELS[article.value.category] : '',
)
const body = computed(() => (article.value ? visibleBody(article.value) : []))
const gated = computed(() => (article.value ? needsMembersGate(article.value) : false))
const credits = computed(() => (article.value ? creditLines(article.value) : []))
</script>

<template>
  <NotFoundView v-if="!article" />
  <article v-else class="article">
    <p class="meta">
      <span v-if="article.sponsored" class="pr" data-testid="article-pr">PR</span>
      <span class="category">{{ label }}</span>
      <time :datetime="article.published_at">{{ formatDate(article.published_at) }}</time>
    </p>
    <h1 data-testid="article-title">{{ article.title }}</h1>
    <p v-if="article.sponsored" class="sponsor" data-testid="article-sponsor">提供：{{ article.sponsor }}</p>
    <p class="lead">{{ article.lead }}</p>

    <div class="body" data-testid="article-body">
      <p v-for="(paragraph, i) in body" :key="i">{{ paragraph }}</p>
    </div>
    <aside v-if="gated" class="gate" data-testid="members-gate">
      <p class="gate-title">会員の方だけがお読みいただけます</p>
    </aside>

    <section v-if="article.items.length > 0" class="items" aria-label="紹介する商品">
      <h2 class="section-title">ITEM</h2>
      <ul>
        <li v-for="item in article.items" :key="item.name" class="item" data-testid="item">
          <span class="brand">{{ item.brand }}</span>
          <span class="item-name" data-testid="item-name">{{ item.name }}</span>
          <span class="item-price" data-testid="item-price">{{ formatPrice(toPrice(item.price)) }}</span>
        </li>
      </ul>
    </section>

    <footer class="credit" data-testid="article-credit">
      <p v-for="line in credits" :key="line">{{ line }}</p>
    </footer>
  </article>
</template>
