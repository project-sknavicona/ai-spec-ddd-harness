<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { api, run } from '../api'

type Book = { id: number; title: string; author: string; isbn: string | null }

const books = ref<Book[]>([])
const title = ref('')
const author = ref('')
const isbn = ref('')
const loaded = ref(false)

async function load() {
  const list = await run(() => api<Book[]>('GET', '/api/books'))
  if (list.ok) {
    books.value = list.value
    loaded.value = true
  }
}

async function submit() {
  const created = await run(() =>
    api<Book>('POST', '/api/books', { title: title.value, author: author.value, isbn: isbn.value }),
  )
  if (created.ok) {
    title.value = author.value = isbn.value = ''
    await load()
  }
}

onMounted(load)
</script>

<template>
  <h1>本の一覧</h1>

  <section class="card">
    <h2>本を登録する</h2>
    <form class="form" novalidate @submit.prevent="submit">
      <label>題名<input v-model="title" type="text" data-testid="book-title" /></label>
      <label>著者<input v-model="author" type="text" data-testid="book-author" /></label>
      <label>ISBN（省略できます）<input v-model="isbn" type="text" data-testid="book-isbn" /></label>
      <button type="submit" data-testid="book-submit">登録する</button>
    </form>
  </section>

  <section class="card">
    <h2>登録した本</h2>
    <p v-if="loaded && books.length === 0" class="empty" data-testid="empty-state">
      まだ本がありません。上の入力に題名と著者を書いて、まず 1 冊登録してください。
    </p>
    <ul v-else class="list">
      <li v-for="b in books" :key="b.id" class="list-row">
        <router-link :to="`/books/${b.id}`" data-testid="book-item">
          <span class="row-title" data-testid="book-title-text">{{ b.title }}</span>
          <span class="row-sub" data-testid="book-author-text">{{ b.author }}</span>
          <span class="row-sub" data-testid="book-isbn-text">{{ b.isbn ?? 'ISBN なし' }}</span>
        </router-link>
      </li>
    </ul>
  </section>
</template>
