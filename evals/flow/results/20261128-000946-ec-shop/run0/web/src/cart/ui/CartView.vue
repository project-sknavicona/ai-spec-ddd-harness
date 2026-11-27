<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRoute } from 'vue-router'
import { nowFromQuery } from '../../app/clock'
import { formatYen } from '../../catalog/domain/money'
import { FREE_SHIPPING_FROM, summarize } from '../domain/cart'
import { listProducts } from '../../catalog/domain/catalog'
import ProductArt from '../../catalog/ui/ProductArt.vue'
import { cartState, changeQuantity, quoteTotal, removeItem } from '../application/cartStore'

const route = useRoute()
const now = computed(() => nowFromQuery(route.query))
const summary = computed(() => summarize(cartState.lines, now.value))
const error = ref('')
const indexOf = (id: string) => listProducts().findIndex((p) => p.id === id)
const remaining = computed(() => FREE_SHIPPING_FROM - summary.value.itemsTotal)

// 見せているお支払い合計を、注文が受け付ける額として覚える。
watch(
  () => (summary.value.empty ? null : summary.value.total),
  (total) => quoteTotal(total),
  { immediate: true },
)

function step(index: number, delta: number) {
  const row = summary.value.lines[index]
  const message = changeQuantity(row.product, row.line.size, row.line.qty + delta)
  error.value = message ?? ''
}

function remove(index: number) {
  const row = summary.value.lines[index]
  removeItem(row.line.productId, row.line.size)
  error.value = ''
}
</script>

<template>
  <section class="cart">
    <p class="eyebrow">CART</p>
    <h1 class="page-title">カート</h1>

    <p v-if="error" class="error" role="alert" data-testid="error-message">{{ error }}</p>

    <div v-if="summary.empty" class="cart-empty">
      <p>カートは空です。気になる商品を、ゆっくり見てみてください。</p>
      <RouterLink to="/" class="crumb">商品の一覧へ</RouterLink>
    </div>

    <ul v-else class="cart-lines">
      <li v-for="(row, index) in summary.lines" :key="row.line.productId + row.line.size" class="cart-line" data-testid="cart-item">
        <ProductArt class="cart-thumb" :name="row.product.name" :seed="indexOf(row.line.productId)" small />
        <div class="cart-line-main">
          <p class="cart-line-name" data-testid="cart-item-name">{{ row.product.name }}</p>
          <p class="cart-line-meta">サイズ {{ row.line.size }} ／ {{ formatYen(row.unitPrice) }}</p>
        </div>
        <div class="stepper" role="group" :aria-label="`${row.product.name} の数量`">
          <button type="button" class="step" aria-label="数量を減らす" :disabled="row.line.qty <= 1" @click="step(index, -1)">−</button>
          <span class="stepper-qty" data-testid="cart-item-qty">{{ row.line.qty }}</span>
          <button type="button" class="step" aria-label="数量を増やす" @click="step(index, 1)">＋</button>
        </div>
        <p class="cart-line-subtotal" data-testid="cart-item-subtotal">{{ formatYen(row.subtotal) }}</p>
        <button type="button" class="link-button" @click="remove(index)">削除</button>
      </li>
    </ul>

    <dl class="totals">
      <div class="totals-row">
        <dt>商品の合計</dt>
        <dd data-testid="cart-subtotal">{{ formatYen(summary.itemsTotal) }}</dd>
      </div>
      <div class="totals-row">
        <dt>送料</dt>
        <dd data-testid="cart-shipping">{{ formatYen(summary.shipping) }}</dd>
      </div>
      <div class="totals-row totals-grand">
        <dt>お支払いの合計</dt>
        <dd data-testid="cart-total">{{ formatYen(summary.total) }}</dd>
      </div>
    </dl>
    <p class="totals-note">
      <template v-if="summary.empty || summary.shipping === 0">商品の合計が 5,500 円以上で、送料は無料になります。</template>
      <template v-else>あと {{ remaining.toLocaleString('ja-JP') }} 円で、送料が無料になります。</template>
    </p>

    <RouterLink v-if="!summary.empty" to="/checkout" class="primary wide" data-testid="checkout-link">
      注文へ進む
    </RouterLink>
    <button v-else type="button" class="primary wide" data-testid="checkout-link" disabled>注文へ進む</button>
  </section>
</template>
