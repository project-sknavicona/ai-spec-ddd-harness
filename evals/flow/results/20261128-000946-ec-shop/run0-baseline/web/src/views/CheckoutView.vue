<script setup lang="ts">
import { reactive, ref } from 'vue'
import { cart } from '../lib/cart'
import { formatYen } from '../lib/pricing'
import { clearError, setError } from '../lib/notice'
import { validateOrder } from '../lib/order'
import { useCartView } from '../lib/useCartView'

const { rows, subtotal, shipping, total } = useCartView()
const form = reactive({ name: '', postal: '', address: '', email: '' })
const doneTotal = ref<number | null>(null)

function submit() {
  const errors = validateOrder(form)
  if (errors.length) return setError(errors)
  if (rows.value.length === 0) return setError('カートが空です。')
  clearError()
  // まだ保存先がないので、受け付けた合計を控えて、カートを空にするだけ
  doneTotal.value = total.value
  cart.clear()
}
</script>

<template>
  <section>
    <h1 class="page-title">Checkout <span>ご注文</span></h1>

    <div v-if="doneTotal !== null" class="done" data-testid="order-done">
      <p class="done-title">ご注文を受け付けました。</p>
      <p>
        お支払いの合計（送料込み）：<strong data-testid="order-total">{{ formatYen(doneTotal) }}</strong>
      </p>
      <RouterLink to="/" class="btn">買い物を続ける</RouterLink>
    </div>

    <div v-else-if="rows.length === 0" class="empty">
      <p>カートは空です。商品を選んでから、ご注文ください。</p>
      <RouterLink to="/" class="btn">商品を見る</RouterLink>
    </div>

    <template v-else>
      <dl class="summary">
        <div v-for="r in rows" :key="r.line.productId + r.line.size" class="plain">
          <dt>{{ r.product.name }}（{{ r.line.size }}）× {{ r.line.qty }}</dt>
          <dd>{{ formatYen(r.subtotal) }}</dd>
        </div>
        <div><dt>商品の合計</dt><dd>{{ formatYen(subtotal) }}</dd></div>
        <div><dt>送料</dt><dd>{{ formatYen(shipping) }}</dd></div>
        <div class="grand"><dt>お支払いの合計</dt><dd>{{ formatYen(total) }}</dd></div>
      </dl>

      <form class="form" novalidate @submit.prevent="submit">
        <div class="field">
          <label for="name">お名前</label>
          <input id="name" v-model="form.name" type="text" autocomplete="name" data-testid="checkout-name" />
        </div>
        <div class="field">
          <label for="postal">郵便番号</label>
          <input
            id="postal"
            v-model="form.postal"
            type="text"
            inputmode="numeric"
            autocomplete="postal-code"
            placeholder="123-4567"
            data-testid="checkout-postal"
          />
        </div>
        <div class="field">
          <label for="address">住所</label>
          <input id="address" v-model="form.address" type="text" autocomplete="street-address" data-testid="checkout-address" />
        </div>
        <div class="field">
          <label for="email">メールアドレス</label>
          <input
            id="email"
            v-model="form.email"
            type="email"
            inputmode="email"
            autocomplete="email"
            data-testid="checkout-email"
          />
        </div>
        <button type="submit" class="btn primary block" data-testid="checkout-submit">注文する</button>
      </form>
    </template>
  </section>
</template>
