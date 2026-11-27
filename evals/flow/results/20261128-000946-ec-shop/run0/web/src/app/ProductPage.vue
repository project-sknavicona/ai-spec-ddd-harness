<script setup lang="ts">
import ProductDetail from '../catalog/ui/ProductDetail.vue'
import AddToCart from '../cart/ui/AddToCart.vue'

defineProps<{ id: string }>()
</script>

<template>
  <ProductDetail :id="id">
    <template #default="{ product, size, soldOut }">
      <AddToCart :product="product" :size="size" :sold-out="soldOut" />
    </template>
  </ProductDetail>
</template>
