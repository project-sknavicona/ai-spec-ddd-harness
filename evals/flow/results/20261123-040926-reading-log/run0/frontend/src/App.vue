<script setup lang="ts">
import { ref } from 'vue'
import BookList from './BookList.vue'
import BookDetailView from './BookDetailView.vue'
import YearlyStatsView from './YearlyStatsView.vue'

const tab = ref<'books' | 'stats'>('books')
const selected = ref<number | null>(null)
</script>

<template>
  <main>
    <h1>読書履歴</h1>
    <nav>
      <button type="button" @click="tab = 'books'">本の一覧</button>
      <button type="button" @click="tab = 'stats'">年ごとの集計</button>
    </nav>
    <template v-if="tab === 'books'">
      <BookList
        @select="selected = $event"
        @removed="selected === $event && (selected = null)"
      />
      <BookDetailView v-if="selected !== null" :key="selected" :book-id="selected" />
    </template>
    <YearlyStatsView v-else />
  </main>
</template>
