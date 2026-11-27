<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { findProduct, isSoldOut, products } from '../lib/products'
import { unitPrice } from '../lib/pricing'
import { parseQty } from '../lib/rules'
import { cart } from '../lib/cart'
import { clearError, setError } from '../lib/notice'
import { useNow } from '../lib/useNow'
import PriceTag from '../components/PriceTag.vue'
import Tile from '../components/Tile.vue'

const props = defineProps<{ id: string }>()
const now = useNow()

const product = computed(() => findProduct(props.id))
const index = computed(() => products.findIndex((p) => p.id === props.id))
const soldOut = computed(() => (product.value ? isSoldOut(product.value) : false))

const size = ref<string | null>(null)
const qty = ref<number | string>(1)
const added = ref('')

watch(
  () => props.id,
  () => {
    size.value = null
    qty.value = 1
    added.value = ''
  },
)

function choose(s: string) {
  size.value = s
  added.value = ''
  clearError()
}

function addToCart() {
  added.value = ''
  const p = product.value
  if (!p) return
  if (soldOut.value) return setError('この商品は売り切れです。')
  if (!size.value) return setError('サイズを選んでください。')
  const q = parseQty(qty.value)
  if (!q.ok) return setError(q.error)
  const error = cart.add(p, size.value, q.qty)
  if (error) return setError(error)
  clearError()
  added.value = `${p.name}（${size.value}）を ${q.qty} 点、カートに入れました。`
}
</script>

<template>
  <section v-if="product" class="detail">
    <Tile :index="index" :label="soldOut ? '売り切れ' : undefined" />
    <div class="detail-body">
      <h1 class="detail-name" data-testid="product-name">{{ product.name }}</h1>
      <PriceTag :price="unitPrice(product, now)" />
      <p class="desc">{{ product.description }}</p>

      <p v-if="soldOut" class="soldout-note" data-testid="sold-out">売り切れ：すべてのサイズが売り切れです。</p>

      <fieldset class="field">
        <legend>サイズ</legend>
        <div class="sizes-pick">
          <button
            v-for="(n, s) in product.stock"
            :key="s"
            type="button"
            class="size"
            :class="{ on: size === s }"
            :disabled="n <= 0"
            :aria-pressed="size === s"
            :data-size="s"
            data-testid="size-option"
            @click="choose(s)"
          >
            {{ s }}
          </button>
        </div>
      </fieldset>

      <div class="field">
        <label for="qty">数量</label>
        <input
          id="qty"
          v-model="qty"
          type="number"
          inputmode="numeric"
          min="1"
          max="5"
          step="1"
          data-testid="quantity"
          @input="added = ''"
        />
      </div>

      <button type="button" class="btn primary block" :disabled="soldOut" data-testid="add-to-cart" @click="addToCart">
        カートに入れる
      </button>

      <p v-if="added" class="notice ok" role="status" data-testid="added-message">
        {{ added }} <RouterLink to="/cart">カートを見る</RouterLink>
      </p>
    </div>
  </section>

  <section v-else>
    <h1 class="page-title">商品が見つかりません</h1>
    <p>お探しの商品は、見つかりませんでした。</p>
    <RouterLink to="/" class="btn">商品一覧へ</RouterLink>
  </section>
</template>
