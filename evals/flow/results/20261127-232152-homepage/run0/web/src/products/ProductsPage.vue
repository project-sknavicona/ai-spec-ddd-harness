<script setup lang="ts">
import { computed } from 'vue'
import { RouterLink, useRoute } from 'vue-router'
import catalog from '../../content/products.json'
import { nowOverride } from '../shell/clock'
import { toJapanDate } from './domain/japan-time'
import { formatPrice, priceWithTax, visibleProducts, type Product } from './domain/product'

const swatch: Record<string, { bg: string; fg: string }> = {
  shokupan: { bg: '#f3dcae', fg: '#c98a3a' },
  croissant: { bg: '#f5d2a0', fg: '#b5651d' },
  anpan: { bg: '#ecc9a4', fg: '#8a4a26' },
  melonpan: { bg: '#f1e2a6', fg: '#c9a23a' },
  stollen: { bg: '#e9dcc8', fg: '#8a5a34' },
}
const colorOf = (id: string) => swatch[id] ?? { bg: '#f3dcae', fg: '#c98a3a' }
const monthDay = (s: string) => {
  const [m, d] = s.split('-').map(Number)
  return `${m} 月 ${d} 日`
}

const props = defineProps<{ products?: Product[] }>()
const route = useRoute()

const items = computed(() => {
  const today = toJapanDate(nowOverride(route.query) ?? new Date())
  return visibleProducts(props.products ?? (catalog as Product[]), today)
})
</script>

<template>
  <section class="products">
    <header class="page-head">
      <p class="eyebrow">こむぎ堂のパン</p>
      <h1>パンのご案内</h1>
      <p class="lead">店頭に並ぶパンの一覧です。値段はすべて、持ち帰りの税込み価格です。</p>
    </header>

    <ul v-if="items.length > 0" class="list">
      <li v-for="p in items" :key="p.id" class="item" data-testid="product-item">
        <div class="thumb" :style="{ background: colorOf(p.id).bg, color: colorOf(p.id).fg }" aria-hidden="true">
          <svg viewBox="0 0 80 60">
            <template v-if="p.id === 'croissant'">
              <path d="M8 40 Q14 14 40 12 Q66 14 72 40 Q60 34 54 40 Q46 32 40 38 Q34 32 26 40 Q20 34 8 40Z" fill="currentColor" />
            </template>
            <template v-else-if="p.id === 'anpan' || p.id === 'melonpan'">
              <ellipse cx="40" cy="34" rx="28" ry="20" fill="currentColor" />
              <circle v-if="p.id === 'anpan'" cx="40" cy="30" r="3.5" fill="#fff8" />
              <path v-else d="M20 28 L60 40 M30 20 L64 34 M18 38 L50 50 M40 16 L68 28" stroke="#fff8" stroke-width="1.6" fill="none" />
            </template>
            <template v-else-if="p.id === 'stollen'">
              <rect x="10" y="20" width="60" height="26" rx="13" fill="currentColor" />
              <circle cx="24" cy="30" r="2" fill="#fff" /><circle cx="40" cy="26" r="2" fill="#fff" /><circle cx="54" cy="32" r="2" fill="#fff" /><circle cx="32" cy="38" r="2" fill="#fff" /><circle cx="48" cy="40" r="2" fill="#fff" />
            </template>
            <template v-else>
              <rect x="14" y="18" width="52" height="32" rx="8" fill="currentColor" />
              <path d="M14 26 Q14 12 28 14 Q40 6 52 14 Q66 12 66 26Z" fill="currentColor" />
            </template>
          </svg>
          <p v-if="p.from && p.to" class="tag">期間限定　{{ monthDay(p.from) }}〜{{ monthDay(p.to) }}</p>
        </div>
        <div class="body">
          <h2 class="name" data-testid="product-name">{{ p.name }}</h2>
          <p class="price" data-testid="product-price">{{ formatPrice(priceWithTax(p.price)) }}</p>
        </div>
      </li>
    </ul>
    <p v-else class="empty">いま販売中の商品はありません</p>

    <p class="more">営業時間や場所は、<RouterLink :to="{ path: '/shop', query: route.query }">店舗案内</RouterLink>をご覧ください。</p>
  </section>
</template>

<style scoped>
.page-head { margin-bottom: 1.75rem; padding: 1.4rem 1.2rem; border-radius: 16px; background: linear-gradient(135deg, #f6e3bd, #fbefd6); }
.eyebrow { margin: 0 0 .25rem; color: var(--accent); font-weight: 700; letter-spacing: .08em; font-size: .9rem; }
h1 { margin: 0 0 .5rem; font-family: var(--font-serif); font-size: 1.8rem; color: var(--brown); }
.lead { margin: 0; color: var(--ink-soft); }
.list { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; justify-content: center; gap: 1rem; }
.item { flex: 1 1 100%; display: flex; flex-direction: column; background: var(--card); border: 1px solid var(--line); border-radius: 16px; overflow: hidden; box-shadow: 0 2px 0 rgb(90 58 36 / 6%); }
.thumb { position: relative; display: flex; align-items: center; justify-content: center; aspect-ratio: 16 / 9; }
.thumb svg { width: 50%; max-width: 200px; height: auto; }
.body { padding: 1rem 1.2rem 1.2rem; display: flex; flex-direction: column; gap: .2rem; }
.name { margin: 0; font-family: var(--font-serif); font-size: 1.25rem; color: var(--brown); }
.price { margin: 0; font-size: 1.05rem; color: var(--accent); font-weight: 700; font-variant-numeric: tabular-nums; }
.tag { position: absolute; top: .7rem; left: .7rem; margin: 0; background: var(--accent); color: #fff; font-size: .85rem; font-weight: 700; padding: .15rem .7rem; border-radius: 999px; }
.empty { background: var(--card); border: 1px dashed var(--line); border-radius: 14px; padding: 2rem 1rem; text-align: center; color: var(--ink-soft); }
.more { margin: 2rem 0 0; text-align: center; color: var(--ink-soft); }
.more a { color: var(--accent); font-weight: 700; }
@media (min-width: 560px) { .item { flex-basis: calc((100% - 1rem) / 2); max-width: calc((100% - 1rem) / 2); } .thumb { aspect-ratio: 4 / 3; } }
@media (min-width: 880px) { .item { flex-basis: calc((100% - 2rem) / 3); max-width: calc((100% - 2rem) / 3); } }
</style>
