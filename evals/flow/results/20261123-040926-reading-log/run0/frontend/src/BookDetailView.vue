<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { addNote, addPurchase, addReading, finishReading, getBook, type BookDetail } from './api'
import { errorMessage, MSG_ALREADY_FINISHED, MSG_NOT_REFRESHED } from './errors'
import { formatYen } from './format'

const props = defineProps<{ bookId: number }>()

const book = ref<BookDetail | null>(null)
const message = ref('')

const purchaseDate = ref('')
const purchasePlace = ref('')
const purchasePrice = ref('')
const readingStarted = ref('')
const readingFinished = ref('')
const noteTexts = ref<Record<number, string>>({})
const finishDates = ref<Record<number, string>>({})

async function reload() {
  book.value = await getBook(props.bookId)
}

// act は、操作を行い、成功したら本を読み直す。失敗したら、表示と入力欄の値はそのままにして、文言を出す。
// 操作は成功したのに読み直しだけ失敗したときは、記録したことを伝える（失敗と見せて、二重に登録させないため）。
async function act(op: () => Promise<unknown>, onDone: () => void, overrides: Partial<Record<number, string>> = {}) {
  try {
    await op()
  } catch (e) {
    message.value = errorMessage(e, overrides)
    return
  }
  onDone()
  try {
    await reload()
    message.value = ''
  } catch {
    message.value = MSG_NOT_REFRESHED
  }
}

onMounted(async () => {
  try {
    await reload()
  } catch (e) {
    message.value = errorMessage(e)
  }
})

// 画面は入力を検査しない。API の 400 に任せる。
const submitPurchase = () =>
  act(
    () =>
      addPurchase(props.bookId, {
        date: purchaseDate.value,
        place: purchasePlace.value,
        price: purchasePrice.value.trim() === '' ? null : Number(purchasePrice.value),
      }),
    () => {
      purchaseDate.value = purchasePlace.value = purchasePrice.value = ''
    },
  )

const submitReading = () =>
  act(
    () =>
      addReading(props.bookId, {
        started: readingStarted.value,
        ...(readingFinished.value ? { finished: readingFinished.value } : {}),
      }),
    () => {
      readingStarted.value = readingFinished.value = ''
    },
  )

const submitNote = (readingId: number) =>
  act(
    () => addNote(readingId, noteTexts.value[readingId] ?? ''),
    () => {
      noteTexts.value[readingId] = ''
    },
  )

const submitFinish = (readingId: number) =>
  act(
    () => finishReading(readingId, finishDates.value[readingId] ?? ''),
    () => {
      finishDates.value[readingId] = ''
    },
    { 409: MSG_ALREADY_FINISHED },
  )
</script>

<template>
  <section v-if="book">
    <h2>{{ book.title }}／{{ book.author }}</h2>
    <p v-if="message" role="alert" data-testid="message">{{ message }}</p>

    <h3>買った記録</h3>
    <ul>
      <li v-for="p in book.purchases" :key="p.id" data-testid="purchase">{{ p.date }} {{ p.place }} {{ formatYen(p.price) }}</li>
    </ul>
    <form @submit.prevent="submitPurchase">
      <label>買った日 <input v-model="purchaseDate" type="date" data-testid="purchase-date" /></label>
      <label>買った場所 <input v-model="purchasePlace" data-testid="purchase-place" /></label>
      <label>金額（円） <input v-model="purchasePrice" inputmode="numeric" data-testid="purchase-price" /></label>
      <button type="submit" data-testid="purchase-submit">買った記録を追加</button>
    </form>

    <h3>読んだ記録</h3>
    <ul>
      <li v-for="r in book.readings" :key="r.id" data-testid="reading">
        <span>{{ r.started }} 〜 {{ r.finished ?? '読書中' }}</span>
        <ul>
          <li v-for="n in r.notes" :key="n.id" data-testid="note">{{ n.text }}</li>
        </ul>
        <form @submit.prevent="submitNote(r.id)">
          <input v-model="noteTexts[r.id]" :data-testid="`note-text-${r.id}`" aria-label="学んだこと" />
          <button type="submit" :data-testid="`note-submit-${r.id}`">学んだことを追加</button>
        </form>
        <form v-if="r.finished === null" @submit.prevent="submitFinish(r.id)">
          <input v-model="finishDates[r.id]" type="date" :data-testid="`finish-date-${r.id}`" aria-label="読み終えた日" />
          <button type="submit" :data-testid="`finish-submit-${r.id}`">読み終えた日を入れる</button>
        </form>
      </li>
    </ul>
    <form @submit.prevent="submitReading">
      <label>読み始めた日 <input v-model="readingStarted" type="date" data-testid="reading-started" /></label>
      <label>読み終えた日（読んでいる途中なら空） <input v-model="readingFinished" type="date" data-testid="reading-finished" /></label>
      <button type="submit" data-testid="reading-submit">読んだ記録を追加</button>
    </form>
  </section>
  <p v-else-if="message" role="alert" data-testid="message">{{ message }}</p>
</template>
