<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { useRouter } from 'vue-router'
import { ApiError, createBook, listBooks, type Book } from '../api'
import { clearError, showError } from '../state'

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
    showError(e instanceof ApiError ? e.message : '操作できませんでした')
  }
  loaded.value = true
}

async function submit() {
  clearError()
  try {
    await createBook({ title: title.value, author: author.value, isbn: isbn.value })
    title.value = ''
    author.value = ''
    isbn.value = ''
    await load()
  } catch (e) {
    showError(e instanceof ApiError ? e.message : '操作できませんでした')
  }
}

onMounted(load)
</script>

<template>
  <section>
    <h1>本の一覧</h1>
    <form class="card form" @submit.prevent="submit">
      <h2>本を登録する</h2>
      <label>題名 <input v-model="title" data-testid="book-title" type="text" /></label>
      <label>著者 <input v-model="author" data-testid="book-author" type="text" /></label>
      <label>ISBN（省略できます） <input v-model="isbn" data-testid="book-isbn" type="text" /></label>
      <button type="submit" data-testid="book-submit">登録する</button>
    </form>
    <p v-if="loaded && books.length === 0" class="empty" data-testid="empty-state">
      まだ本がありません。上のフォームから、最初の 1 冊を登録しましょう。
    </p>
    <ul class="list">
      <li
        v-for="b in books"
        :key="b.id"
        class="card item"
        data-testid="book-item"
        @click="router.push(`/books/${b.id}`)"
      >
        <strong>{{ b.title }}</strong>
        <span>{{ b.author }}</span>
        <span v-if="b.isbn" class="muted">ISBN {{ b.isbn }}</span>
      </li>
    </ul>
  </section>
</template>
