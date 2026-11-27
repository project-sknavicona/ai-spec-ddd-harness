<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  ApiError, createNote, createPurchase, createReading, deleteBook, getBook, purchasePayload, readingPayload,
  type BookDetail,
} from '../api'
import { formatDate, formatYen } from '../format'
import { clearError, showError } from '../state'

const route = useRoute()
const router = useRouter()
const id = Number(route.params.id)
const book = ref<BookDetail | null>(null)

async function load() {
  try {
    book.value = await getBook(id)
  } catch (e) {
    showError(e instanceof ApiError ? e.message : '操作できませんでした')
  }
}

async function remove() {
  if (!window.confirm('この本を消します。よろしいですか。')) return
  clearError()
  try {
    await deleteBook(id)
    await router.push('/')
  } catch (e) {
    showError(e instanceof ApiError ? e.message : '操作できませんでした')
  }
}

const purchaseDate = ref('')
const purchasePlace = ref('')
const purchasePrice = ref<string | number>('')

async function addPurchase() {
  clearError()
  try {
    await createPurchase(id, purchasePayload(purchaseDate.value, purchasePlace.value, purchasePrice.value))
    purchaseDate.value = ''
    purchasePlace.value = ''
    purchasePrice.value = ''
    await load()
  } catch (e) {
    showError(e instanceof ApiError ? e.message : '操作できませんでした')
  }
}

const readingStarted = ref('')
const readingFinished = ref('')
const noteTexts = ref<Record<number, string>>({})

async function addReading() {
  clearError()
  try {
    await createReading(id, readingPayload(readingStarted.value, readingFinished.value))
    readingStarted.value = ''
    readingFinished.value = ''
    await load()
  } catch (e) {
    showError(e instanceof ApiError ? e.message : '操作できませんでした')
  }
}

async function addNote(readingId: number) {
  clearError()
  try {
    await createNote(readingId, noteTexts.value[readingId] ?? '')
    noteTexts.value[readingId] = ''
    await load()
  } catch (e) {
    showError(e instanceof ApiError ? e.message : '操作できませんでした')
  }
}

onMounted(load)
</script>

<template>
  <section>
    <h1 data-testid="book-detail-title">{{ book?.title ?? '本の画面' }}</h1>
    <template v-if="book">
    <p>{{ book.author }}</p>
    <p class="muted">ISBN：<span data-testid="book-detail-isbn">{{ book.isbn ?? 'なし' }}</span></p>
    <h2>買った記録</h2>
    <form class="card form" @submit.prevent="addPurchase">
      <label>買った日 <input v-model="purchaseDate" data-testid="purchase-date" type="date" /></label>
      <label>買った場所 <input v-model="purchasePlace" data-testid="purchase-place" type="text" /></label>
      <label>価格（円） <input v-model="purchasePrice" data-testid="purchase-price" type="number" /></label>
      <button type="submit" data-testid="purchase-submit">買った記録を残す</button>
    </form>
    <p v-if="book.purchases.length === 0" class="empty">買った記録はまだありません。</p>
    <ul class="list">
      <li v-for="p in book.purchases" :key="p.id" class="card item" data-testid="purchase-item">
        <span>{{ formatDate(p.date) }}</span>
        <span>{{ p.place }}</span>
        <strong>{{ formatYen(p.price) }}</strong>
      </li>
    </ul>
    <h2>読んだ記録</h2>
    <form class="card form" @submit.prevent="addReading">
      <label>読み始めた日 <input v-model="readingStarted" data-testid="reading-started" type="date" /></label>
      <label>読み終えた日（読書中なら空のまま） <input v-model="readingFinished" data-testid="reading-finished" type="date" /></label>
      <button type="submit" data-testid="reading-submit">読んだ記録を残す</button>
    </form>
    <p v-if="book.readings.length === 0" class="empty">読んだ記録はまだありません。</p>
    <ul class="list">
      <li v-for="r in book.readings" :key="r.id" class="card" data-testid="reading-item">
        <strong>{{ formatDate(r.started) }} 〜 {{ r.finished ? formatDate(r.finished) : '読書中' }}</strong>
        <ul class="notes">
          <li v-for="n in r.notes" :key="n.id" data-testid="note-item">{{ n.text }}</li>
        </ul>
        <p v-if="r.notes.length === 0" class="muted">学んだことはまだありません。</p>
        <form class="form" @submit.prevent="addNote(r.id)">
          <label>学んだこと <input v-model="noteTexts[r.id]" data-testid="note-text" type="text" /></label>
          <button type="submit" data-testid="note-submit">学んだことを残す</button>
        </form>
      </li>
    </ul>
    <button type="button" class="danger" data-testid="book-delete" @click="remove">この本を消す</button>
    </template>
  </section>
</template>
