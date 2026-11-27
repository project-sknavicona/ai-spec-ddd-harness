<script setup lang="ts">
import { ref, watch } from 'vue'
import type { Product } from '../../catalog/domain/product'
import { parseQuantity } from '../domain/cart'
import { addItem } from '../application/cartStore'

const props = defineProps<{ product: Product; size: string | null; soldOut: boolean }>()

const quantity = ref<string | number>('1')
const error = ref('')
const added = ref('')

watch(
  () => [props.product.id, props.size],
  () => {
    error.value = ''
    added.value = ''
  },
)

function submit() {
  error.value = ''
  added.value = ''
  if (props.size === null) {
    error.value = 'サイズを選んでください。'
    return
  }
  const qty = parseQuantity(String(quantity.value ?? ''))
  if (qty === null) {
    error.value = '数量は 1 以上の整数で入力してください。'
    return
  }
  const message = addItem(props.product, props.size, qty)
  if (message) {
    error.value = message
    return
  }
  error.value = ''
  added.value = `サイズ ${props.size} を ${qty} 点、カートに入れました。`
}
</script>

<template>
  <form class="buy" novalidate @submit.prevent="submit">
    <div class="buy-row">
      <label class="qty-field">
        <span class="label">数量</span>
        <input
          v-model="quantity"
          type="number"
          inputmode="numeric"
          min="1"
          step="1"
          class="qty-input"
          data-testid="quantity"
          :disabled="soldOut"
        />
      </label>
      <button type="submit" class="primary" data-testid="add-to-cart" :disabled="soldOut">
        カートに入れる
      </button>
    </div>
    <p v-if="error" class="error" role="alert" data-testid="error-message">{{ error }}</p>
    <p v-if="added" class="added" role="status">
      {{ added }}
      <RouterLink to="/cart" class="crumb">カートを見る</RouterLink>
    </p>
  </form>
</template>
