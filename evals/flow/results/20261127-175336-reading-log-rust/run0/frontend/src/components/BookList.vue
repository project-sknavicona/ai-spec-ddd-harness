<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { ApiError, type Api, type Book } from '../api'

const props = defineProps<{ api: Api }>()
const emit = defineEmits<{ select: [id: number]; deleted: [id: number] }>()

const books = ref<Book[]>([])
const title = ref('')
const author = ref('')
const message = ref('')

onMounted(async () => {
  try {
    books.value = await props.api.listBooks()
  } catch {
    message.value = '本の一覧を取得できませんでした'
  }
})

async function register() {
  message.value = ''
  try {
    const book = await props.api.createBook(title.value, author.value)
    books.value.push(book)
    title.value = ''
    author.value = ''
  } catch {
    message.value = '登録できませんでした'
  }
}

async function remove(id: number) {
  message.value = ''
  try {
    await props.api.deleteBook(id)
    books.value = books.value.filter((b) => b.id !== id)
    emit('deleted', id)
  } catch (e) {
    message.value =
      e instanceof ApiError && e.status === 409
        ? '買った記録か読んだ記録がある本は削除できません'
        : '削除できませんでした'
  }
}
</script>

<template>
  <section>
    <h2>本の一覧</h2>
    <p v-if="books.length === 0">本がまだありません</p>
    <ul>
      <li v-for="b in books" :key="b.id" data-testid="book">
        <span>{{ b.title }}</span>（<span>{{ b.author }}</span>）
        <button data-testid="open" @click="emit('select', b.id)">履歴を見る</button>
        <button data-testid="delete" @click="remove(b.id)">削除</button>
      </li>
    </ul>
    <p v-if="message" role="alert" data-testid="message">{{ message }}</p>
    <form @submit.prevent="register">
      <label>題名 <input v-model="title" data-testid="title" /></label>
      <label>著者 <input v-model="author" data-testid="author" /></label>
      <button type="submit" data-testid="register">登録</button>
    </form>
  </section>
</template>
