<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { deleteBook } from '../books'
import { getBookDetail, type BookDetail } from '../records'
import PurchaseSection from '../components/PurchaseSection.vue'
import ReadingSection from '../components/ReadingSection.vue'
import { clearError, showError } from '../error'

const route = useRoute()
const router = useRouter()
const id = Number(route.params.id)
const book = ref<BookDetail | null>(null)

async function load() {
  try {
    book.value = await getBookDetail(id)
  } catch (e) {
    showError(e)
  }
}

async function remove() {
  if (!window.confirm('この本を消します。よろしいですか？')) return
  try {
    await deleteBook(id)
    clearError()
    await router.push('/')
  } catch (e) {
    showError(e)
  }
}

onMounted(load)
</script>

<template>
  <section v-if="book" class="card">
    <h2 class="section-title" data-testid="book-detail-title">{{ book.title }}</h2>
    <dl class="meta">
      <dt>著者</dt>
      <dd>{{ book.author }}</dd>
      <dt>ISBN</dt>
      <dd data-testid="book-detail-isbn">{{ book.isbn ?? '未登録' }}</dd>
    </dl>
    <button type="button" class="button danger" data-testid="book-delete" @click="remove">この本を消す</button>
  </section>
  <template v-if="book">
    <PurchaseSection :book-id="book.id" :purchases="book.purchases" @changed="load" />
    <ReadingSection :book-id="book.id" :readings="book.readings" @changed="load" />
  </template>
</template>
