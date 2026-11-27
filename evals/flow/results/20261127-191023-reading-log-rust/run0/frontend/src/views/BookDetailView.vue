<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { api, messageOf, type BookDetail } from '../api'
import { formatDate, formatYen } from '../format'

const props = defineProps<{ id: string }>()
const router = useRouter()
const book = ref<BookDetail | null>(null)
const error = ref('')

const purchaseDate = ref('')
const purchasePlace = ref('')
const purchasePrice = ref<number | string>('')

const readingStarted = ref('')
const readingFinished = ref('')
const finishDates = ref<Record<number, string>>({})
const noteTexts = ref<Record<number, string>>({})

async function load() {
  try {
    book.value = await api.getBook(Number(props.id))
  } catch (e) {
    error.value = messageOf(e)
  }
}

async function remove() {
  if (!window.confirm('この本を消します。よろしいですか。')) return
  error.value = ''
  try {
    await api.deleteBook(Number(props.id))
    router.push('/')
  } catch (e) {
    error.value = messageOf(e)
  }
}

async function recordPurchase() {
  error.value = ''
  const body: { date?: string; place?: string; price?: number } = {}
  if (purchaseDate.value !== '') body.date = purchaseDate.value
  if (purchasePlace.value !== '') body.place = purchasePlace.value
  if (purchasePrice.value !== '') body.price = Number(purchasePrice.value)
  try {
    await api.createPurchase(Number(props.id), body)
    purchaseDate.value = ''
    purchasePlace.value = ''
    purchasePrice.value = ''
    await load()
  } catch (e) {
    error.value = messageOf(e)
  }
}

async function recordReading() {
  error.value = ''
  const body: { started?: string; finished?: string } = {}
  if (readingStarted.value !== '') body.started = readingStarted.value
  if (readingFinished.value !== '') body.finished = readingFinished.value
  try {
    await api.createReading(Number(props.id), body)
    readingStarted.value = ''
    readingFinished.value = ''
    await load()
  } catch (e) {
    error.value = messageOf(e)
  }
}

async function finishReading(readingId: number) {
  error.value = ''
  const date = finishDates.value[readingId] ?? ''
  try {
    await api.finishReading(readingId, date === '' ? undefined : date)
    delete finishDates.value[readingId]
    await load()
  } catch (e) {
    error.value = messageOf(e)
  }
}

async function addNote(readingId: number) {
  error.value = ''
  try {
    await api.createNote(readingId, noteTexts.value[readingId] ?? '')
    delete noteTexts.value[readingId]
    await load()
  } catch (e) {
    error.value = messageOf(e)
  }
}

onMounted(load)
</script>

<template>
  <section>
    <p v-if="error" class="error" role="alert" data-testid="error-message">{{ error }}</p>
    <div v-if="book" class="card">
      <h2 data-testid="book-detail-title">{{ book.title }}</h2>
      <p class="muted">{{ book.author }}</p>
      <p data-testid="book-detail-isbn">ISBN：{{ book.isbn ?? 'ISBN なし' }}</p>
      <button type="button" class="danger" data-testid="book-delete" @click="remove">この本を消す</button>
    </div>

    <section v-if="book" class="card">
      <h3>買った記録</h3>
      <p v-if="book.purchases.length === 0" class="empty">まだ買った記録はありません。</p>
      <ul v-else class="records">
        <li v-for="p in book.purchases" :key="p.id" data-testid="purchase-item">
          <span>{{ formatDate(p.date) }}</span>
          <span class="muted">{{ p.place ?? '場所の記録なし' }}</span>
          <span class="amount">{{ formatYen(p.price) }}</span>
        </li>
      </ul>
      <form class="form" @submit.prevent="recordPurchase">
        <label>買った日<input v-model="purchaseDate" type="date" data-testid="purchase-date" /></label>
        <label>買った場所（任意）<input v-model="purchasePlace" type="text" data-testid="purchase-place" /></label>
        <label>価格（円）<input v-model="purchasePrice" type="number" data-testid="purchase-price" /></label>
        <button type="submit" data-testid="purchase-submit">買った記録を残す</button>
      </form>
    </section>

    <section v-if="book" class="card">
      <h3>読んだ記録</h3>
      <p v-if="book.readings.length === 0" class="empty">まだ読んだ記録はありません。</p>
      <ul v-else class="records">
        <li v-for="r in book.readings" :key="r.id" class="reading" data-testid="reading-item">
          <div class="reading-head">
            <span>{{ formatDate(r.started) }} 〜 {{ r.finished ? formatDate(r.finished) : '' }}</span>
            <span v-if="!r.finished" class="badge">読書中</span>
          </div>
          <form v-if="!r.finished" class="inline-form" @submit.prevent="finishReading(r.id)">
            <label>読み終えた日<input v-model="finishDates[r.id]" type="date" data-testid="reading-finish-date" /></label>
            <button type="submit" data-testid="reading-finish-submit">読み終えた日を入れる</button>
          </form>
          <h4>学んだこと</h4>
          <p v-if="r.notes.length === 0" class="muted">まだ学んだことはありません。</p>
          <ul v-else class="notes">
            <li v-for="n in r.notes" :key="n.id" data-testid="note-item">{{ n.text }}</li>
          </ul>
          <form class="inline-form" @submit.prevent="addNote(r.id)">
            <label>学んだこと<input v-model="noteTexts[r.id]" type="text" data-testid="note-text" /></label>
            <button type="submit" data-testid="note-submit">学んだことを残す</button>
          </form>
        </li>
      </ul>
      <form class="form" @submit.prevent="recordReading">
        <label>読み始めた日<input v-model="readingStarted" type="date" data-testid="reading-started" /></label>
        <label>読み終えた日（読書中なら空）<input v-model="readingFinished" type="date" data-testid="reading-finished" /></label>
        <button type="submit" data-testid="reading-submit">読んだ記録を残す</button>
      </form>
    </section>
  </section>
</template>
