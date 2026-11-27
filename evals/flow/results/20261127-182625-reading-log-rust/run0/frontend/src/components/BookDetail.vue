<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { addNote, addPurchase, addReading, getBook, type BookDetailData } from '../api/client'

const props = defineProps<{ bookId: number }>()

const book = ref<BookDetailData | null>(null)
const date = ref('')
const place = ref('')
const price = ref('')
const message = ref('')
const started = ref('')
const finished = ref('')
const noteTexts = ref<Record<number, string>>({})

onMounted(async () => {
  try {
    book.value = await getBook(props.bookId)
  } catch {
    message.value = '本を取得できませんでした'
  }
})

async function submitPurchase() {
  message.value = ''
  if (!/^[0-9]+$/.test(price.value.trim())) {
    message.value = '価格は 0 以上の整数で入力してください'
    return
  }
  try {
    const p = await addPurchase(props.bookId, {
      date: date.value,
      place: place.value,
      price: Number(price.value.trim()),
    })
    if (book.value) {
      book.value.purchases = [...book.value.purchases, p].sort(
        (a, b) => a.date.localeCompare(b.date) || a.id - b.id,
      )
    }
    date.value = ''
    place.value = ''
    price.value = ''
  } catch {
    message.value = '記録できませんでした'
  }
}

async function submitReading() {
  message.value = ''
  try {
    const r = await addReading(props.bookId, {
      started: started.value,
      ...(finished.value ? { finished: finished.value } : {}),
    })
    if (book.value) {
      book.value.readings = [...book.value.readings, r].sort(
        (a, b) => a.started.localeCompare(b.started) || a.id - b.id,
      )
    }
    started.value = ''
    finished.value = ''
  } catch {
    message.value = '記録できませんでした'
  }
}

async function submitNote(readingId: number) {
  message.value = ''
  try {
    const n = await addNote(readingId, noteTexts.value[readingId] ?? '')
    const reading = book.value?.readings.find((r) => r.id === readingId)
    if (reading) reading.notes = [...(reading.notes ?? []), n]
    noteTexts.value[readingId] = ''
  } catch {
    message.value = '記録できませんでした'
  }
}
</script>

<template>
  <section>
    <p v-if="message" role="alert">{{ message }}</p>
    <template v-if="book">
      <h2>{{ book.title }}（{{ book.author }}）</h2>
      <h3>買った記録</h3>
      <ul data-list="purchases">
        <li v-for="p in book.purchases" :key="p.id">{{ p.date }}　{{ p.place }}　{{ p.price }}円</li>
      </ul>
      <form name="purchase-form" @submit.prevent="submitPurchase">
        <label>買った日 <input name="purchase-date" v-model="date" placeholder="2026-03-01" /></label>
        <label>場所 <input name="purchase-place" v-model="place" /></label>
        <label>価格（円） <input name="purchase-price" v-model="price" inputmode="numeric" /></label>
        <button type="submit">買った記録を追加</button>
      </form>
      <h3>読んだ記録</h3>
      <ul data-list="readings">
        <li v-for="r in book.readings" :key="r.id">
          {{ r.started }} 〜 {{ r.finished ?? '読書中' }}
          <h4>学んだこと</h4>
          <ul>
            <li v-for="n in r.notes ?? []" :key="n.id">{{ n.text }}</li>
          </ul>
          <form name="note-form" @submit.prevent="submitNote(r.id)">
            <label>学んだこと <input name="note-text" v-model="noteTexts[r.id]" /></label>
            <button type="submit">学んだことを追加</button>
          </form>
        </li>
      </ul>
      <form name="reading-form" @submit.prevent="submitReading">
        <label>読み始めた日 <input name="reading-started" v-model="started" placeholder="2026-04-01" /></label>
        <label>読み終えた日（任意） <input name="reading-finished" v-model="finished" placeholder="2026-04-10" /></label>
        <button type="submit">読んだ記録を追加</button>
      </form>
    </template>
  </section>
</template>
