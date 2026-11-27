<script setup lang="ts">
import { ref } from 'vue'
import { addPurchase, deletePurchase, type Purchase } from '../records'
import { formatDate, formatYen } from '../format'
import { clearError, showError } from '../error'

const props = defineProps<{ bookId: number; purchases: Purchase[] }>()
const emit = defineEmits<{ changed: [] }>()

const date = ref('')
const place = ref('')
const price = ref('')

async function submit() {
  try {
    await addPurchase(props.bookId, {
      date: date.value,
      ...(place.value.trim() ? { place: place.value } : {}),
      ...(price.value !== '' ? { price: Number(price.value) } : {}),
    })
    clearError()
    date.value = ''
    place.value = ''
    price.value = ''
    emit('changed')
  } catch (e) {
    showError(e)
  }
}

async function remove(purchase: Purchase) {
  if (!window.confirm('この買った記録を消します。よろしいですか？')) return
  try {
    await deletePurchase(purchase.id)
    clearError()
    emit('changed')
  } catch (e) {
    showError(e)
  }
}
</script>

<template>
  <section class="card">
    <h3 class="section-title">買った記録</h3>
    <p v-if="purchases.length === 0" class="empty" data-testid="purchase-empty">買った記録は、まだありません。</p>
    <ul v-else class="list">
      <li v-for="purchase in purchases" :key="purchase.id" class="list-item" data-testid="purchase-item">
        <span class="item-title">{{ formatDate(purchase.date) }}</span>
        <span class="item-sub">{{ purchase.place ?? '場所の記録なし' }}</span>
        <span class="item-price">{{ formatYen(purchase.price) }}</span>
        <button type="button" class="button danger small" data-testid="purchase-delete" @click="remove(purchase)">
          消す
        </button>
      </li>
    </ul>
    <form class="form" @submit.prevent="submit">
      <label class="field">
        <span>買った日</span>
        <input v-model="date" type="date" data-testid="purchase-date" />
      </label>
      <label class="field">
        <span>買った場所（省略できます）</span>
        <input v-model="place" type="text" data-testid="purchase-place" />
      </label>
      <label class="field">
        <span>価格（円）</span>
        <input v-model="price" type="number" step="any" data-testid="purchase-price" />
      </label>
      <button type="submit" class="button primary" data-testid="purchase-submit">買った記録を記録する</button>
    </form>
  </section>
</template>
