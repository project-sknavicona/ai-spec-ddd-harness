<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { nowFromQuery } from '../../app/clock'
import { findProduct, listProducts } from '../domain/catalog'
import { currentPrice, isSoldOut, sizeAvailable, sizes } from '../domain/product'
import { formatYen } from '../domain/money'
import ProductArt from './ProductArt.vue'

const props = defineProps<{ id: string }>()
const route = useRoute()
const now = computed(() => nowFromQuery(route.query))
const product = computed(() => findProduct(props.id))
const index = computed(() => listProducts().findIndex((p) => p.id === props.id))
const price = computed(() => (product.value ? currentPrice(product.value, now.value) : undefined))
const soldOut = computed(() => (product.value ? isSoldOut(product.value) : false))
const selectedSize = ref<string | null>(null)

watch(
  () => props.id,
  () => {
    selectedSize.value = null
  },
)

function choose(size: string) {
  if (product.value && sizeAvailable(product.value, size)) selectedSize.value = size
}
</script>

<template>
  <section v-if="product && price" class="detail">
    <ProductArt :name="product.name" :seed="index" />
    <div class="detail-body">
      <p class="eyebrow"><RouterLink to="/" class="crumb">商品の一覧</RouterLink></p>
      <h1 class="detail-name">{{ product.name }}</h1>
      <p class="detail-price">
        <span class="price-now" :class="{ sale: price.onSale }" data-testid="product-price">{{
          formatYen(price.price)
        }}</span>
        <s v-if="price.originalPrice !== undefined" class="price-was" data-testid="product-original-price">{{
          formatYen(price.originalPrice)
        }}</s>
        <span v-if="price.onSale" class="badge">SALE</span>
      </p>
      <p class="detail-desc">{{ product.description }}</p>

      <fieldset class="sizes">
        <legend class="label">サイズ</legend>
        <div class="size-row">
          <button
            v-for="size in sizes(product)"
            :key="size"
            type="button"
            class="size"
            :class="{ selected: selectedSize === size }"
            :data-size="size"
            :disabled="!sizeAvailable(product, size)"
            :aria-pressed="selectedSize === size"
            data-testid="size-option"
            @click="choose(size)"
          >
            {{ size }}
          </button>
        </div>
        <p v-if="soldOut" class="soldout" data-testid="sold-out">
          申し訳ありません、こちらの商品は売り切れです。
        </p>
      </fieldset>
      <slot :product="product" :size="selectedSize" :sold-out="soldOut" />
    </div>
  </section>
  <section v-else class="detail-missing">
    <p class="error" data-testid="error-message">この商品は見つかりませんでした。</p>
    <RouterLink to="/" class="crumb">商品の一覧へ戻る</RouterLink>
  </section>
</template>
