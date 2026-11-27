<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { api, errorText, type Book } from '../api'

const books = ref<Book[]>([])
const title = ref('')
const author = ref('')
const isbn = ref('')
const error = ref('')

async function load() {
  try {
    books.value = await api.listBooks()
  } catch (e) {
    error.value = errorText(e)
  }
}

async function submit() {
  error.value = ''
  if (!title.value.trim()) {
    error.value = '題名を入れてください'
    return
  }
  if (!author.value.trim()) {
    error.value = '著者を入れてください'
    return
  }
  try {
    const body: { title: string; author: string; isbn?: string } = { title: title.value, author: author.value }
    if (isbn.value.trim()) body.isbn = isbn.value
    const book = await api.addBook(body)
    books.value.push(book)
    title.value = ''
    author.value = ''
    isbn.value = ''
  } catch (e) {
    error.value = errorText(e)
  }
}

onMounted(load)
</script>

<template>
  <section>
    <h2>本の一覧</h2>
    <p v-if="error" class="error" data-testid="error-message">{{ error }}</p>
    <form @submit.prevent="submit">
      <label>題名 <input v-model="title" data-testid="book-title" /></label>
      <label>著者 <input v-model="author" data-testid="book-author" /></label>
      <label>ISBN（省略できます） <input v-model="isbn" data-testid="book-isbn" /></label>
      <button type="submit" data-testid="book-submit">登録する</button>
    </form>
    <p v-if="books.length === 0" data-testid="empty-state">まだ本がありません。上の欄から登録してください。</p>
    <ul>
      <li v-for="b in books" :key="b.id">
        <router-link :to="`/books/${b.id}`" data-testid="book-item">{{ b.title }}（{{ b.author }}）</router-link>
      </li>
    </ul>
  </section>
</template>
