<script setup lang="ts">
import { computed } from 'vue'
import data from '../../content/products.json'
import { Catalog, formatTaxIncluded } from './catalog'

// 画面が「今」とみなす日本時間の日時は、画面の共通部分（app）が決めて、渡してくる
const props = defineProps<{ instant: string }>()
const catalog = new Catalog(data)
const items = computed(() => catalog.onSale(props.instant))
</script>

<template>
  <main class="products">
    <h1 class="page-title">パンと値段</h1>
    <ul class="product-list">
      <li v-for="p in items" :key="p.data.id" class="product-card" data-testid="product-item">
        <span class="product-name" data-testid="product-name">{{ p.name }}</span>
        <span class="product-price" data-testid="product-price">{{ formatTaxIncluded(p.price) }}</span>
      </li>
    </ul>
    <p class="product-note">価格はすべて持ち帰りの税込み（8%）です。</p>
  </main>
</template>
