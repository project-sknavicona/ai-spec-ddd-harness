<script setup lang="ts">
import { computed } from 'vue'
import { useNow } from '../composables/useNow'
import { formatPrice, productsOn, TAX_PERCENT } from '../lib/products'

const now = useNow()
const items = computed(() => productsOn(now.value))
</script>

<template>
  <section class="card">
    <h1>商品と価格</h1>
    <p class="note">価格はすべて税込み（消費税 {{ TAX_PERCENT }}%・持ち帰り）です。</p>
    <ul class="product-list">
      <li v-for="p in items" :key="p.id" class="product" data-testid="product-item">
        <span class="name" data-testid="product-name">{{ p.name }}</span>
        <span class="price" data-testid="product-price">{{ formatPrice(p.price) }}</span>
      </li>
    </ul>
    <p class="note">季節の商品は、販売期間中だけ並びます。その日の品ぞろえは、お電話でもお問い合わせください。</p>
  </section>
</template>
