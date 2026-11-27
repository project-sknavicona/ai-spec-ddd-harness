<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { nowFromQuery } from '../../app/clock'
import { listProducts } from '../domain/catalog'
import { currentPrice, isSoldOut } from '../domain/product'
import { formatYen } from '../domain/money'
import ProductArt from './ProductArt.vue'

const route = useRoute()
const now = computed(() => nowFromQuery(route.query))
const items = computed(() =>
  listProducts().map((product, index) => ({
    product,
    index,
    price: currentPrice(product, now.value),
    soldOut: isSoldOut(product),
  })),
)
</script>

<template>
  <section class="catalog">
    <div class="hero">
      <p class="eyebrow">ORBIT SUPPLY — SELECT</p>
      <h1 class="hero-title">いつもの暮らしに、<br />ちょうどいい一着を。</h1>
      <p class="hero-lead">長く使える素材と、静かなシルエット。毎日の軌道に寄り添う定番を集めました。</p>
    </div>
    <p class="count">全 {{ items.length }} 点 ／ 価格はすべて税込です</p>
    <ul class="grid">
      <li v-for="item in items" :key="item.product.id">
        <RouterLink
          :to="`/products/${item.product.id}`"
          class="card"
          data-testid="product-card"
        >
          <ProductArt :name="item.product.name" :seed="item.index" :sold-out="item.soldOut" />
          <div class="card-body">
            <p class="card-no">No. {{ String(item.index + 1).padStart(2, '0') }}</p>
            <h2 class="card-name" data-testid="product-name">{{ item.product.name }}</h2>
            <p class="card-price">
              <span class="price-now" :class="{ sale: item.price.onSale }" data-testid="product-price">{{
                formatYen(item.price.price)
              }}</span>
              <span v-if="item.price.onSale" class="badge">SALE</span>
            </p>
          </div>
        </RouterLink>
      </li>
    </ul>
  </section>
</template>
