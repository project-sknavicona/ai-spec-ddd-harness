<script setup lang="ts">
import { formatYen } from '../format'
import { useStats } from '../composables/useStats'

const { year, stats, message, load } = useStats()
</script>

<template>
  <h1>年ごとの集計</h1>
  <form data-testid="stats-form" @submit.prevent="load">
    <label>年 <input v-model="year" name="year" type="text" inputmode="numeric" @change="load" /></label>
    <button type="submit">表示</button>
  </form>
  <p v-if="message" role="alert">{{ message }}</p>
  <dl v-if="stats" data-testid="stats-result">
    <dt>{{ stats.year }} 年</dt>
    <dd>読み終えた本 {{ stats.books_finished }} 冊</dd>
    <dd>読み終えた回数 {{ stats.readings_finished }} 回</dd>
    <dd>買った金額 {{ formatYen(stats.spent) }}</dd>
  </dl>
</template>
