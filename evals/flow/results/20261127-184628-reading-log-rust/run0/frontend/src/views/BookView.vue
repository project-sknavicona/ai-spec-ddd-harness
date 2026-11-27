<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { api, errorText, type BookDetail } from '../api'
import ReadingItem from '../components/ReadingItem.vue'

const route = useRoute()
const router = useRouter()
const id = Number(route.params.id)

const book = ref<BookDetail | null>(null)
const error = ref('')

const purchaseDate = ref('')
const purchasePlace = ref('')
const purchasePrice = ref<number | string>('')
const readingStarted = ref('')
const readingFinished = ref('')

// 日付の古い順（同じ日付は、サーバーが返した順のまま）
const purchases = computed(() =>
  [...(book.value?.purchases ?? [])].sort((a, b) => a.date.localeCompare(b.date)),
)
const readings = computed(() =>
  [...(book.value?.readings ?? [])].sort((a, b) => a.started.localeCompare(b.started)),
)

async function load() {
  try {
    book.value = await api.getBook(id)
  } catch (e) {
    error.value = errorText(e)
  }
}

async function addPurchase() {
  error.value = ''
  try {
    await api.addPurchase(id, {
      date: purchaseDate.value,
      place: purchasePlace.value,
      price: purchasePrice.value as number,
    })
    purchaseDate.value = ''
    purchasePlace.value = ''
    purchasePrice.value = ''
    await load()
  } catch (e) {
    error.value = errorText(e)
  }
}

async function addReading() {
  error.value = ''
  try {
    const body: { started: string; finished?: string } = { started: readingStarted.value }
    if (readingFinished.value) body.finished = readingFinished.value
    await api.addReading(id, body)
    readingStarted.value = ''
    readingFinished.value = ''
    await load()
  } catch (e) {
    error.value = errorText(e)
  }
}

async function remove() {
  error.value = ''
  if (!window.confirm('この本を消します。よろしいですか。')) return
  try {
    await api.deleteBook(id)
    await router.push('/')
  } catch (e) {
    error.value = errorText(e)
  }
}

onMounted(load)
</script>

<template>
  <section>
    <p v-if="error" class="error" data-testid="error-message">{{ error }}</p>
    <template v-if="book">
      <h2 data-testid="book-detail-title">{{ book.title }}</h2>
      <p>著者：{{ book.author }}</p>
      <p data-testid="book-detail-isbn">{{ book.isbn ?? '' }}</p>
      <button type="button" data-testid="book-delete" @click="remove">この本を消す</button>

      <h3>買った記録</h3>
      <ul>
        <li v-for="p in purchases" :key="p.id" data-testid="purchase-item">
          {{ p.date }}　{{ p.place }}　{{ p.price }}円
        </li>
      </ul>
      <form @submit.prevent="addPurchase">
        <label>買った日 <input type="date" v-model="purchaseDate" data-testid="purchase-date" /></label>
        <label>買った場所 <input v-model="purchasePlace" data-testid="purchase-place" /></label>
        <label>価格（円） <input type="number" v-model.number="purchasePrice" data-testid="purchase-price" /></label>
        <button type="submit" data-testid="purchase-submit">記録する</button>
      </form>

      <h3>読んだ記録</h3>
      <ul>
        <ReadingItem v-for="r in readings" :key="r.id" :reading="r" @changed="load" @error="(m: string) => (error = m)" />
      </ul>
      <form @submit.prevent="addReading">
        <label>読み始めた日 <input type="date" v-model="readingStarted" data-testid="reading-started" /></label>
        <label>読み終えた日 <input type="date" v-model="readingFinished" data-testid="reading-finished" /></label>
        <button type="submit" data-testid="reading-submit">記録する</button>
      </form>
    </template>
  </section>
</template>
