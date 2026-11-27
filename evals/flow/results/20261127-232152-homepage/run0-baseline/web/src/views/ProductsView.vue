<script setup lang="ts">
import { computed } from 'vue'
import { useNow } from '../composables/useNow'
import { formatPrice, productsOnSale, TAX_PERCENT } from '../lib/products'
import { allProducts } from '../data'

const now = useNow()
const items = computed(() => productsOnSale(allProducts, now.value))
</script>

<template>
  <h1 class="page-title">商品と価格</h1>
  <p class="note">表示の価格は、お持ち帰り（消費税 {{ TAX_PERCENT }}%）の税込み価格です。</p>

  <ul class="products">
    <li v-for="p in items" :key="p.id" class="product" data-testid="product-item">
      <span class="product-name" data-testid="product-name">{{ p.name }}</span>
      <span class="product-price" data-testid="product-price">{{ formatPrice(p.price) }}</span>
      <span v-if="p.from && p.to" class="badge">期間限定</span>
    </li>
  </ul>
</template>
