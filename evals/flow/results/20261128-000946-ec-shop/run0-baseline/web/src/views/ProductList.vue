<script setup lang="ts">
import { products, isSoldOut } from '../lib/products'
import { unitPrice } from '../lib/pricing'
import { useNow } from '../lib/useNow'
import PriceTag from '../components/PriceTag.vue'
import Tile from '../components/Tile.vue'

const now = useNow()
</script>

<template>
  <section>
    <h1 class="page-title">All Items <span>商品一覧</span></h1>
    <ul class="grid">
      <li v-for="(p, i) in products" :key="p.id">
        <RouterLink :to="`/products/${p.id}`" class="card" data-testid="product-card">
          <Tile :index="i" :label="isSoldOut(p) ? '売り切れ' : unitPrice(p, now).onSale ? 'SALE' : undefined" />
          <h2 class="card-name" data-testid="product-name">{{ p.name }}</h2>
          <PriceTag :price="unitPrice(p, now)" />
          <p class="sizes">
            <span v-for="(n, size) in p.stock" :key="size" :class="{ out: n <= 0 }">{{ size }}</span>
          </p>
        </RouterLink>
      </li>
    </ul>
  </section>
</template>
