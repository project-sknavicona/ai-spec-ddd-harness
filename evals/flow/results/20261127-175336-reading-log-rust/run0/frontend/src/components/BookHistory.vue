<script setup lang="ts">
import { ref, watch } from 'vue'
import type { Api, BookDetail, ReadingWithNotes } from '../api'

const props = defineProps<{ api: Api; bookId: number }>()

const book = ref<BookDetail | null>(null)
const message = ref('')

const purchaseDate = ref('')
const purchasePlace = ref('')
const purchasePrice = ref('')
const readingStarted = ref('')
const noteTexts = ref<Record<number, string>>({})
const finishDates = ref<Record<number, string>>({})

watch(
  () => props.bookId,
  async (id) => {
    message.value = ''
    try {
      book.value = await props.api.getBook(id)
    } catch {
      book.value = null
      message.value = '履歴を取得できませんでした'
    }
  },
  { immediate: true },
)

const yen = (n: number) => `${n.toLocaleString('en-US')} 円`

async function addPurchase() {
  if (!book.value) return
  message.value = ''
  const price = purchasePrice.value.trim() === '' ? undefined : Number(purchasePrice.value)
  try {
    const p = await props.api.addPurchase(book.value.id, {
      date: purchaseDate.value,
      place: purchasePlace.value,
      price,
    })
    book.value.purchases.push(p)
  } catch {
    message.value = '記録できませんでした'
  }
}

async function addReading() {
  if (!book.value) return
  message.value = ''
  try {
    const r = await props.api.addReading(book.value.id, { started: readingStarted.value })
    book.value.readings.push({ ...r, notes: [] })
  } catch {
    message.value = '記録できませんでした'
  }
}

async function addNote(r: ReadingWithNotes) {
  message.value = ''
  try {
    const n = await props.api.addNote(r.id, noteTexts.value[r.id] ?? '')
    r.notes.push(n)
    noteTexts.value[r.id] = ''
  } catch {
    message.value = '記録できませんでした'
  }
}

async function finish(r: ReadingWithNotes) {
  message.value = ''
  try {
    const updated = await props.api.finishReading(r.id, finishDates.value[r.id] ?? '')
    r.finished = updated.finished
  } catch {
    message.value = '記録できませんでした'
  }
}
</script>

<template>
  <section v-if="book">
    <h2>{{ book.title }}（{{ book.author }}）の履歴</h2>
    <p v-if="message" role="alert" data-testid="message">{{ message }}</p>

    <h3>買った記録</h3>
    <ul>
      <li v-for="p in book.purchases" :key="p.id" data-testid="purchase">
        {{ p.date }} {{ p.place }} {{ yen(p.price) }}
      </li>
    </ul>
    <form @submit.prevent="addPurchase">
      <label>買った日 <input v-model="purchaseDate" data-testid="purchase-date" /></label>
      <label>場所 <input v-model="purchasePlace" data-testid="purchase-place" /></label>
      <label>値段（円） <input v-model="purchasePrice" data-testid="purchase-price" /></label>
      <button type="submit" data-testid="add-purchase">買った記録を追加</button>
    </form>

    <h3>読んだ記録</h3>
    <ul>
      <li v-for="r in book.readings" :key="r.id" data-testid="reading">
        <div>
          {{ r.started }} 〜 <span v-if="r.finished">{{ r.finished }}</span
          ><span v-else>読書中</span>
        </div>
        <ul>
          <li v-for="n in r.notes" :key="n.id" data-testid="note">{{ n.text }}</li>
        </ul>
        <form @submit.prevent="addNote(r)">
          <label>学んだこと <input v-model="noteTexts[r.id]" data-testid="note-text" /></label>
          <button type="submit" data-testid="add-note">学んだことを追加</button>
        </form>
        <form v-if="!r.finished" @submit.prevent="finish(r)">
          <label>読み終えた日 <input v-model="finishDates[r.id]" data-testid="finish-date" /></label>
          <button type="submit" data-testid="finish">読み終えた</button>
        </form>
      </li>
    </ul>
    <form @submit.prevent="addReading">
      <label>読み始めた日 <input v-model="readingStarted" data-testid="reading-started" /></label>
      <button type="submit" data-testid="add-reading">読んだ記録を追加</button>
    </form>
  </section>
  <p v-else-if="message" role="alert" data-testid="message">{{ message }}</p>
</template>
