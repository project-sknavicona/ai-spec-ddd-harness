<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { createBook, listBooks, type Book } from '../books'
import { clearError, showError } from '../error'

const router = useRouter()
const books = ref<Book[]>([])
const loaded = ref(false)
const title = ref('')
const author = ref('')
const isbn = ref('')

async function load() {
  try {
    books.value = await listBooks()
  } catch (e) {
    showError(e)
  } finally {
    loaded.value = true
  }
}

async function submit() {
  try {
    const body = { title: title.value, author: author.value, ...(isbn.value.trim() ? { isbn: isbn.value } : {}) }
    await createBook(body)
    clearError()
    title.value = ''
    author.value = ''
    isbn.value = ''
    await load()
  } catch (e) {
    showError(e)
  }
}

function open(book: Book) {
  router.push(`/books/${book.id}`)
}

onMounted(load)
</script>

<template>
  <section class="card">
    <h2 class="section-title">本を登録する</h2>
    <form class="form" @submit.prevent="submit">
      <label class="field">
        <span>題名</span>
        <input v-model="title" type="text" data-testid="book-title" />
      </label>
      <label class="field">
        <span>著者</span>
        <input v-model="author" type="text" data-testid="book-author" />
      </label>
      <label class="field">
        <span>ISBN（省略できます）</span>
        <input v-model="isbn" type="text" data-testid="book-isbn" />
      </label>
      <button type="submit" class="button primary" data-testid="book-submit">登録する</button>
    </form>
  </section>

  <section class="card">
    <h2 class="section-title">本の一覧</h2>
    <p v-if="loaded && books.length === 0" class="empty" data-testid="empty-state">
      まだ本が登録されていません。まず、上の入力欄から本を登録してください。
    </p>
    <ul v-else class="list">
      <li
        v-for="book in books"
        :key="book.id"
        class="list-item clickable"
        data-testid="book-item"
        @click="open(book)"
      >
        <span class="item-title">{{ book.title }}</span>
        <span class="item-sub">{{ book.author }}</span>
      </li>
    </ul>
  </section>
</template>
