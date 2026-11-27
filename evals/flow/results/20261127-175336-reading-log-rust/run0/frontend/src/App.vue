<script setup lang="ts">
import { ref } from 'vue'
import { createHttpApi } from './api'
import BookList from './components/BookList.vue'
import BookHistory from './components/BookHistory.vue'
import YearlyStats from './components/YearlyStats.vue'

const api = createHttpApi()
const selected = ref<number | null>(null)

/** 開いている本を削除したら、履歴の画面を閉じる。 */
function onDeleted(id: number) {
  if (selected.value === id) selected.value = null
}
</script>

<template>
  <main>
    <h1>読書履歴</h1>
    <BookList :api="api" @select="selected = $event" @deleted="onDeleted" />
    <BookHistory v-if="selected !== null" :key="selected" :api="api" :book-id="selected" />
    <YearlyStats :api="api" />
  </main>
</template>
