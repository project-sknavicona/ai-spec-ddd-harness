<script setup lang="ts">
import { cart } from '../lib/cart'
import { formatYen } from '../lib/pricing'
import { clearError, setError } from '../lib/notice'
import { useCartView } from '../lib/useCartView'
import PriceTag from '../components/PriceTag.vue'

const { rows, subtotal, shipping, total } = useCartView()

function plus(row: (typeof rows.value)[number]) {
  const error = cart.increase(row.line)
  if (error) setError(error)
  else clearError()
}
</script>

<template>
  <section>
    <h1 class="page-title">Cart <span>カート</span></h1>

    <div v-if="rows.length === 0" class="empty">
      <p>カートは空です。</p>
      <RouterLink to="/" class="btn">商品を見る</RouterLink>
    </div>

    <template v-else>
      <ul class="lines">
        <li v-for="r in rows" :key="r.line.productId + r.line.size" class="line" data-testid="cart-item">
          <div class="line-main">
            <RouterLink :to="`/products/${r.product.id}`" class="line-name" data-testid="cart-item-name">{{
              r.product.name
            }}</RouterLink>
            <p class="line-size">サイズ：{{ r.line.size }}</p>
            <PriceTag :price="r.price" />
          </div>
          <div class="line-side">
            <div class="stepper">
              <button type="button" aria-label="数量を減らす" :disabled="r.line.qty <= 1" @click="cart.decrease(r.line)">−</button>
              <span class="qty" data-testid="cart-item-qty">{{ r.line.qty }}</span>
              <button type="button" aria-label="数量を増やす" @click="plus(r)">＋</button>
            </div>
            <p class="line-subtotal" data-testid="cart-item-subtotal">{{ formatYen(r.subtotal) }}</p>
            <button type="button" class="link" @click="cart.remove(r.line)">削除</button>
          </div>
        </li>
      </ul>

      <dl class="summary">
        <div><dt>商品の合計</dt><dd data-testid="cart-subtotal">{{ formatYen(subtotal) }}</dd></div>
        <div><dt>送料</dt><dd data-testid="cart-shipping">{{ formatYen(shipping) }}</dd></div>
        <div class="grand"><dt>お支払いの合計</dt><dd data-testid="cart-total">{{ formatYen(total) }}</dd></div>
      </dl>
      <p v-if="shipping > 0" class="small">あと {{ formatYen(5500 - subtotal) }}で送料無料になります。</p>

      <RouterLink to="/checkout" class="btn primary block" data-testid="checkout-link">注文へ進む</RouterLink>
    </template>
  </section>
</template>
