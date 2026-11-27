<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { createBook, deleteBook, listBooks, type Book } from './api'
import { errorMessage, MSG_EMPTY, MSG_HAS_RECORDS, MSG_TITLE_AUTHOR } from './errors'

const emit = defineEmits<{ select: [id: number]; removed: [id: number] }>()

const books = ref<Book[]>([])
const loaded = ref(false)
const loadFailed = ref(false)
const message = ref('')
const title = ref('')
const author = ref('')
const isbn = ref('')

onMounted(async () => {
  try {
    books.value = await listBooks()
  } catch (e) {
    loadFailed.value = true
    message.value = errorMessage(e)
  } finally {
    loaded.value = true
  }
})

async function register() {
  if (!title.value.trim() || !author.value.trim()) {
    message.value = MSG_TITLE_AUTHOR
    return
  }
  try {
    const book = await createBook({ title: title.value, author: author.value, ...(isbn.value ? { isbn: isbn.value } : {}) })
    books.value = [...books.value, book]
    title.value = author.value = isbn.value = ''
    message.value = ''
  } catch (e) {
    message.value = errorMessage(e)
  }
}

async function remove(id: number) {
  try {
    await deleteBook(id)
    books.value = books.value.filter((b) => b.id !== id)
    message.value = ''
    emit('removed', id)
  } catch (e) {
    message.value = errorMessage(e, { 409: MSG_HAS_RECORDS })
  }
}
</script>

<template>
  <section>
    <h2>本の一覧</h2>
    <p v-if="message" role="alert" data-testid="message">{{ message }}</p>
    <p v-if="loaded && !loadFailed && books.length === 0">{{ MSG_EMPTY }}</p>
    <ul>
      <li v-for="b in books" :key="b.id" data-testid="book">
        <span>{{ b.title }}／{{ b.author }}</span>
        <button type="button" :data-testid="`select-${b.id}`" @click="emit('select', b.id)">履歴を見る</button>
        <button type="button" :data-testid="`delete-${b.id}`" @click="remove(b.id)">削除</button>
      </li>
    </ul>
    <form @submit.prevent="register">
      <h3>本の登録</h3>
      <label>題名 <input v-model="title" data-testid="title" /></label>
      <label>著者 <input v-model="author" data-testid="author" /></label>
      <label>ISBN（なくてもよい） <input v-model="isbn" data-testid="isbn" /></label>
      <button type="submit" data-testid="register">登録</button>
    </form>
  </section>
</template>
