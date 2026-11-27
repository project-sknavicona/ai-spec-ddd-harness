<script setup lang="ts">
import { useBookList } from '../composables/useBookList'

const { books, title, author, isbn, messages, register } = useBookList()
</script>

<template>
  <h1>本の一覧</h1>
  <div v-if="messages.length > 0" role="alert">
    <p v-for="m in messages" :key="m">{{ m }}</p>
  </div>
  <form data-testid="register-form" @submit.prevent="register">
    <label>題名 <input v-model="title" name="title" type="text" /></label>
    <label>著者 <input v-model="author" name="author" type="text" /></label>
    <label>ISBN <input v-model="isbn" name="isbn" type="text" /></label>
    <button type="submit">登録</button>
  </form>
  <p v-if="books.length === 0">まだ本がありません</p>
  <ul v-else>
    <li v-for="b in books" :key="b.id" data-testid="book-item">
      <RouterLink :to="`/books/${b.id}`">{{ b.title }}</RouterLink>
      <span>{{ b.author }}</span>
    </li>
  </ul>
</template>
