<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { createBook, listBooks, type Book } from '../api/client'

const emit = defineEmits<{ select: [id: number] }>()
const books = ref<Book[]>([])
const title = ref('')
const author = ref('')
const isbn = ref('')
const message = ref('')

onMounted(async () => {
  try {
    books.value = await listBooks()
  } catch {
    message.value = '一覧を取得できませんでした'
  }
})

async function submit() {
  message.value = ''
  try {
    const book = await createBook({
      title: title.value,
      author: author.value,
      ...(isbn.value ? { isbn: isbn.value } : {}),
    })
    books.value = [...books.value, book]
    title.value = ''
    author.value = ''
    isbn.value = ''
  } catch {
    message.value = '登録できませんでした'
  }
}
</script>

<template>
  <section>
    <h2>本の一覧</h2>
    <p v-if="message" role="alert">{{ message }}</p>
    <ul>
      <li v-for="b in books" :key="b.id">
        {{ b.title }}（{{ b.author }}）
        <button type="button" @click="emit('select', b.id)">履歴を開く</button>
      </li>
    </ul>
    <form @submit.prevent="submit">
      <label>題名 <input name="title" v-model="title" /></label>
      <label>著者 <input name="author" v-model="author" /></label>
      <label>ISBN（任意） <input name="isbn" v-model="isbn" /></label>
      <button type="submit">登録</button>
    </form>
  </section>
</template>
