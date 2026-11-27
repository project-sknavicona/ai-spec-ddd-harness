<script setup lang="ts">
import { ref } from 'vue'
import BookList from './components/BookList.vue'
import BookDetail from './components/BookDetail.vue'
import YearlyStats from './components/YearlyStats.vue'

const selected = ref<number | null>(null)
</script>

<template>
  <main>
    <h1>読書記録</h1>
    <BookList @select="selected = $event" />
    <BookDetail v-if="selected !== null" :key="selected" :book-id="selected" />
    <YearlyStats />
  </main>
</template>
