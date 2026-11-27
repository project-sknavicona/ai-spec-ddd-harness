<script setup lang="ts">
import { computed } from 'vue'
import records from '../../content/products.json'
import { Product, type ProductRecord } from './product'
import { formatPrice } from './price'

const props = defineProps<{ now: { year: number; month: number; day: number } }>()

const onSale = computed(() =>
  (records as ProductRecord[]).map((r) => new Product(r)).filter((p) => p.isOnSale(props.now)),
)
</script>

<template>
  <div class="products">
    <h1>商品</h1>
    <ul class="product-list">
      <li v-for="p in onSale" :key="p.id" class="product" data-testid="product-item">
        <span class="product__name" data-testid="product-name">{{ p.name }}</span>
        <span class="product__price" data-testid="product-price">{{ formatPrice(p.priceIncludingTax) }}</span>
      </li>
    </ul>
  </div>
</template>
