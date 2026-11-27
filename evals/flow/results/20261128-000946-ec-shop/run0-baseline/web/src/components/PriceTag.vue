<script setup lang="ts">
import type { UnitPrice } from '../lib/pricing'
import { formatYen } from '../lib/pricing'

defineProps<{ price: UnitPrice }>()
</script>

<template>
  <p class="price" :class="{ sale: price.onSale }">
    <span class="now" data-testid="product-price">{{ formatYen(price.current) }}</span>
    <s v-if="price.onSale" class="was" data-testid="product-original-price">{{ formatYen(price.original) }}</s>
  </p>
</template>
