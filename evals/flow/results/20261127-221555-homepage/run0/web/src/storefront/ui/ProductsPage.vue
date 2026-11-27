<script setup lang="ts">
import { computed } from 'vue'
import type { Jst } from '../domain/jst'
import { formatPrice, taxIncluded, visibleProducts, type Product } from '../domain/products'
import defaultProducts from '../../../content/products.json'

const props = withDefaults(defineProps<{ now: Jst; products?: Product[] }>(), {
  products: () => defaultProducts as Product[],
})
const items = computed(() => visibleProducts(props.products, props.now))
</script>

<template>
  <main class="products">
    <h1>商品</h1>
    <ul v-if="items.length > 0">
      <li v-for="p in items" :key="p.id" data-testid="product-item">
        <span data-testid="product-name">{{ p.name }}</span>
        <span data-testid="product-price">{{ formatPrice(taxIncluded(p.price)) }}</span>
      </li>
    </ul>
    <p v-else>ただいま、ご案内できる商品はありません</p>
  </main>
</template>
