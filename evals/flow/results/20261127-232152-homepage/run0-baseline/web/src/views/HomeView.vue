<script setup lang="ts">
import { computed } from 'vue'
import { useNow } from '../composables/useNow'
import { getOpenStatus, HOURS_TEXT } from '../lib/shop'
import { productsOnSale } from '../lib/products'
import { formatFullDate } from '../lib/calendar'
import { allProducts } from '../data'

const now = useNow()
const status = computed(() => getOpenStatus(now.value))
const seasonal = computed(() =>
  productsOnSale(allProducts, now.value).filter((p) => p.from && p.to),
)
</script>

<template>
  <section class="hero">
    <p class="eyebrow">町のパン屋</p>
    <h1>こむぎ堂</h1>
    <p class="lead">毎日の食卓に、焼きたてのパンを。</p>

    <div class="status" :class="`status-${status.state}`">
      <p class="status-date">{{ formatFullDate(now) }}</p>
      <p class="status-label" data-testid="open-status">{{ status.label }}</p>
      <p class="status-detail">{{ status.detail }}</p>
      <p class="status-hours">営業時間 {{ HOURS_TEXT }}</p>
    </div>
  </section>

  <section v-if="seasonal.length" class="card seasonal">
    <h2>季節の商品</h2>
    <p v-for="p in seasonal" :key="p.id">
      <strong>{{ p.name }}</strong>を販売中です。
    </p>
    <RouterLink to="/products" class="text-link">商品と価格を見る →</RouterLink>
  </section>

  <section class="card">
    <h2>こむぎ堂について</h2>
    <p>
      こむぎ堂は、町の小さなパン屋です。角食パン、クロワッサン、こしあんぱん、メロンパンなど、
      普段づかいのパンを毎日焼いています。
    </p>
    <p>お持ち帰り専用です。お近くにお越しの際は、お気軽にお立ち寄りください。</p>
  </section>

  <section class="tiles">
    <RouterLink to="/products" class="tile">
      <span class="tile-title">商品と価格</span>
      <span class="tile-text">売っているパンと税込みの値段</span>
    </RouterLink>
    <RouterLink to="/shop" class="tile">
      <span class="tile-title">店舗案内</span>
      <span class="tile-text">場所・営業時間・定休日</span>
    </RouterLink>
    <RouterLink to="/contact" class="tile">
      <span class="tile-title">お問い合わせ</span>
      <span class="tile-text">ご質問・ご相談はこちら</span>
    </RouterLink>
  </section>
</template>
