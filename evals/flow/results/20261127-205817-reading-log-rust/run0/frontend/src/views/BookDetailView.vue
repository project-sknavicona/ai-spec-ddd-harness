<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { api, run } from '../api'
import { yen } from '../format'

type Note = { id: number; reading_id: number; text: string }
type Reading = { id: number; book_id: number; started: string; finished: string | null; notes: Note[] }
type Purchase = { id: number; book_id: number; date: string; place: string; price: number }
type Book = {
  id: number
  title: string
  author: string
  isbn: string | null
  purchases: Purchase[]
  readings: Reading[]
}

const route = useRoute()
const router = useRouter()
const book = ref<Book | null>(null)
const bookPath = `/api/books/${route.params.id}`

const purchaseDate = ref('')
const purchasePlace = ref('')
const purchasePrice = ref<number | string>('')
const readingStarted = ref('')
const readingFinished = ref('')
// 読んだ記録ごとの入力（読み終えた日・学んだこと）
const finishDates = ref<Record<number, string>>({})
const noteTexts = ref<Record<number, string>>({})

async function load() {
  const res = await run(() => api<Book>('GET', bookPath))
  if (res.ok) book.value = res.value
}

async function remove() {
  if (!book.value) return
  if (!window.confirm(`「${book.value.title}」を消してよいですか。`)) return
  const done = await run(() => api('DELETE', `/api/books/${book.value!.id}`))
  if (done.ok) router.push('/')
}

async function addPurchase() {
  const price = purchasePrice.value === '' ? undefined : Number(purchasePrice.value)
  const res = await run(() =>
    api('POST', `${bookPath}/purchases`, { date: purchaseDate.value, place: purchasePlace.value, price }),
  )
  if (res.ok) {
    purchaseDate.value = purchasePlace.value = ''
    purchasePrice.value = ''
    await load()
  }
}

async function addReading() {
  const body: { started: string; finished?: string } = { started: readingStarted.value }
  if (readingFinished.value) body.finished = readingFinished.value
  const res = await run(() => api('POST', `${bookPath}/readings`, body))
  if (res.ok) {
    readingStarted.value = readingFinished.value = ''
    await load()
  }
}

async function setFinished(r: Reading) {
  const res = await run(() =>
    api('PATCH', `/api/readings/${r.id}`, { finished: finishDates.value[r.id] ?? '' }),
  )
  if (res.ok) {
    finishDates.value[r.id] = ''
    await load()
  }
}

async function addNote(r: Reading) {
  const res = await run(() =>
    api('POST', `/api/readings/${r.id}/notes`, { text: noteTexts.value[r.id] ?? '' }),
  )
  if (res.ok) {
    noteTexts.value[r.id] = ''
    await load()
  }
}

onMounted(load)
</script>

<template>
  <h1 v-if="!book">本の記録</h1>
  <template v-if="book">
    <h1 data-testid="book-detail-title">{{ book.title }}</h1>
    <p class="meta">
      <span>{{ book.author }}</span>
      <span data-testid="book-detail-isbn">{{ book.isbn ?? 'ISBN なし' }}</span>
    </p>

    <p v-if="book.purchases.length === 0 && book.readings.length === 0" class="empty">
      この本には、まだ記録がありません。買った記録や読んだ記録を残しましょう。
    </p>

    <section class="card">
      <h2>買った記録</h2>
      <ul class="list">
        <li v-for="p in book.purchases" :key="p.id" class="list-row row" data-testid="purchase-item">
          <span>{{ p.date }}</span>
          <span>{{ p.place }}</span>
          <span class="amount">{{ yen(p.price) }}</span>
        </li>
      </ul>
      <form class="form" novalidate @submit.prevent="addPurchase">
        <label>買った日<input v-model="purchaseDate" type="date" data-testid="purchase-date" /></label>
        <label>買った場所<input v-model="purchasePlace" type="text" data-testid="purchase-place" /></label>
        <label>価格（円）<input v-model="purchasePrice" type="number" min="0" step="1" data-testid="purchase-price" /></label>
        <button type="submit" data-testid="purchase-submit">買った記録を残す</button>
      </form>
    </section>

    <section class="card">
      <h2>読んだ記録</h2>
      <ul class="list">
        <li v-for="r in book.readings" :key="r.id" class="reading" data-testid="reading-item">
          <div class="row">
            <span>{{ r.started }} 〜 {{ r.finished ?? '' }}</span>
            <span v-if="r.finished === null" class="badge">読書中</span>
          </div>
          <form class="inline-form" novalidate @submit.prevent="setFinished(r)">
            <label>読み終えた日
              <input v-model="finishDates[r.id]" type="date" data-testid="reading-finish-date" />
            </label>
            <button type="submit" data-testid="reading-finish-submit">読み終えた日を入れる</button>
          </form>
          <ul class="notes">
            <li v-for="n in r.notes" :key="n.id" data-testid="note-item">{{ n.text }}</li>
          </ul>
          <form class="inline-form" novalidate @submit.prevent="addNote(r)">
            <label>学んだこと
              <input v-model="noteTexts[r.id]" type="text" data-testid="note-text" />
            </label>
            <button type="submit" data-testid="note-submit">学んだことを残す</button>
          </form>
        </li>
      </ul>
      <form class="form" novalidate @submit.prevent="addReading">
        <label>読み始めた日<input v-model="readingStarted" type="date" data-testid="reading-started" /></label>
        <label>読み終えた日（読書中なら空）<input v-model="readingFinished" type="date" data-testid="reading-finished" /></label>
        <button type="submit" data-testid="reading-submit">読んだ記録を残す</button>
      </form>
    </section>

    <button type="button" class="danger" data-testid="book-delete" @click="remove">この本を消す</button>
  </template>
</template>
