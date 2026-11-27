<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { api, messageOf, type Book } from '../api'

const router = useRouter()
const books = ref<Book[]>([])
const loaded = ref(false)
const error = ref('')
const title = ref('')
const author = ref('')
const isbn = ref('')

async function load() {
  try {
    books.value = await api.listBooks()
    loaded.value = true
  } catch (e) {
    error.value = messageOf(e)
  }
}

async function submit() {
  error.value = ''
  try {
    const body: { title: string; author: string; isbn?: string } = { title: title.value, author: author.value }
    if (isbn.value !== '') body.isbn = isbn.value
    await api.createBook(body)
    title.value = ''
    author.value = ''
    isbn.value = ''
    books.value = await api.listBooks()
  } catch (e) {
    error.value = messageOf(e)
  }
}

onMounted(load)
</script>

<template>
  <section>
    <h2>本の一覧</h2>
    <p v-if="error" class="error" role="alert" data-testid="error-message">{{ error }}</p>

    <form class="card form" @submit.prevent="submit">
      <h3>本を登録する</h3>
      <label>題名<input v-model="title" type="text" data-testid="book-title" /></label>
      <label>著者<input v-model="author" type="text" data-testid="book-author" /></label>
      <label>ISBN（任意）<input v-model="isbn" type="text" data-testid="book-isbn" /></label>
      <button type="submit" data-testid="book-submit">登録する</button>
    </form>

    <p v-if="loaded && books.length === 0" class="empty" data-testid="empty-state">
      まだ本が登録されていません。題名と著者を入力して、最初の本を登録しましょう。
    </p>
    <ul v-else class="list">
      <li
        v-for="b in books"
        :key="b.id"
        class="card list-item"
        data-testid="book-item"
        @click="router.push(`/books/${b.id}`)"
      >
        <strong>{{ b.title }}</strong>
        <span class="muted">{{ b.author }}</span>
      </li>
    </ul>
  </section>
</template>
