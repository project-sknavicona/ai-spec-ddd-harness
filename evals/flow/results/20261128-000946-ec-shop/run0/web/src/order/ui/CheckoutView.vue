<script setup lang="ts">
import { computed, reactive, ref } from 'vue'
import { useRoute } from 'vue-router'
import { nowFromQuery } from '../../app/clock'
import { formatYen } from '../domain/money'
import type { CustomerField, CustomerInput } from '../domain/order'
import { validateCustomer, type Order } from '../domain/order'
import { submitOrder } from '../application/orderFlow'
import { summarize, type CartSummary } from '../../cart/domain/cart'
import { cartState } from '../../cart/application/cartStore'

const route = useRoute()
const now = computed(() => nowFromQuery(route.query))

const form = reactive<CustomerInput>({ name: '', postal: '', address: '', email: '' })
const errors = ref<string[]>([])
const invalid = ref<Partial<Record<CustomerField, string>>>({})
const done = ref<Order | null>(null)
const receipt = ref<{ summary: CartSummary; address: string; name: string } | null>(null)
const preview = computed(() => summarize(cartState.lines, now.value))

function submit() {
  const checked = validateCustomer(form)
  invalid.value = checked.ok ? {} : { ...checked.errors }
  const before = summarize(cartState.lines, now.value)
  const result = submitOrder(form, now.value)
  errors.value = result.errors
  if (result.ok && result.order) {
    receipt.value = { summary: before, address: `〒${result.order.customer.postal.replace(/^(\d{3})/, '$1-')} ${result.order.customer.address}`, name: result.order.customer.name }
    done.value = result.order
  }
}
</script>

<template>
  <section class="checkout">
    <p class="eyebrow">{{ done ? 'ORDER COMPLETE' : 'CHECKOUT' }}</p>

    <div v-if="done" class="done" role="status">
      <h1 class="page-title" data-testid="order-done">ご注文を受け付けました</h1>
      <p class="done-total">
        お支払いの合計（送料込み）
        <strong data-testid="order-total">{{ formatYen(done.total) }}</strong>
      </p>
      <p class="done-note">このたびは、ORBIT SUPPLY をご利用いただき、ありがとうございます。ご注文の内容とお届け先は、次のとおりです。</p>
      <div v-if="receipt" class="receipt">
        <ul class="receipt-lines">
          <li v-for="row in receipt.summary.lines" :key="row.line.productId + row.line.size">
            <span>{{ row.product.name }}（サイズ {{ row.line.size }}）× {{ row.line.qty }}</span>
            <span v-if="receipt.summary.total === done.total">{{ formatYen(row.subtotal) }}</span>
          </li>
        </ul>
        <p v-if="receipt.summary.total === done.total" class="receipt-ship">
          <span>送料</span><span>{{ formatYen(receipt.summary.shipping) }}</span>
        </p>
        <p class="receipt-to">お届け先：{{ receipt.name }} 様 ／ {{ receipt.address }}</p>
      </div>
      <RouterLink to="/" class="primary link-primary">商品の一覧へ戻る</RouterLink>
    </div>

    <form v-else class="checkout-form" novalidate @submit.prevent="submit">
      <h1 class="page-title">ご注文</h1>
      <p class="checkout-lead">お届け先を入力してください。すべて必須です。</p>
      <p v-if="!preview.empty" class="checkout-summary">
        ご注文：{{ preview.lines.reduce((n, l) => n + l.line.qty, 0) }} 点 ／ お支払いの合計 {{ formatYen(cartState.quotedTotal ?? preview.total) }}
      </p>

      <div v-if="errors.length" class="error" role="alert" data-testid="error-message">
        <p v-for="message in errors" :key="message">{{ message }}</p>
      </div>

      <label class="field">
        <span class="label">氏名</span>
        <input v-model="form.name" placeholder="山田 太郎" type="text" autocomplete="name" class="text-input" :aria-invalid="invalid.name ? 'true' : undefined" data-testid="checkout-name" />
        <span v-if="invalid.name" class="field-error">{{ invalid.name }}</span>
      </label>
      <label class="field">
        <span class="label">郵便番号</span>
        <input v-model="form.postal" type="text" inputmode="numeric" autocomplete="postal-code" placeholder="150-0001" class="text-input" :aria-invalid="invalid.postal ? 'true' : undefined" data-testid="checkout-postal" />
        <span v-if="invalid.postal" class="field-error">{{ invalid.postal }}</span>
      </label>
      <label class="field">
        <span class="label">住所</span>
        <input v-model="form.address" placeholder="東京都渋谷区神宮前 1-1-1" type="text" autocomplete="street-address" class="text-input" :aria-invalid="invalid.address ? 'true' : undefined" data-testid="checkout-address" />
        <span v-if="invalid.address" class="field-error">{{ invalid.address }}</span>
      </label>
      <label class="field">
        <span class="label">メールアドレス</span>
        <input v-model="form.email" placeholder="name@example.com" type="email" inputmode="email" autocomplete="email" class="text-input" :aria-invalid="invalid.email ? 'true' : undefined" data-testid="checkout-email" />
        <span v-if="invalid.email" class="field-error">{{ invalid.email }}</span>
      </label>

      <button type="submit" class="primary wide" data-testid="checkout-submit">注文する</button>
    </form>
  </section>
</template>
