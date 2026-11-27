<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { api, errorText, type YearlyStats } from '../api'

const year = ref<number | string>(new Date().getFullYear())
const stats = ref<YearlyStats | null>(null)
const error = ref('')

async function show() {
  error.value = ''
  const y = Number(year.value)
  if (!/^\d{4}$/.test(String(year.value)) || y < 1000 || y > 9999) {
    error.value = '年は 4 桁の整数で入れてください'
    return
  }
  try {
    stats.value = await api.yearly(y)
  } catch (e) {
    error.value = errorText(e)
  }
}

onMounted(show)
</script>

<template>
  <section>
    <h2>年ごとの集計</h2>
    <p v-if="error" class="error" data-testid="error-message">{{ error }}</p>
    <form @submit.prevent="show">
      <label>年 <input type="number" v-model.number="year" data-testid="stats-year" /></label>
      <button type="submit" data-testid="stats-submit">集計を出す</button>
    </form>
    <dl v-if="stats">
      <dt>読み終えた本の数</dt>
      <dd data-testid="stats-books-finished">{{ stats.books_finished }}</dd>
      <dt>読み終えた回数</dt>
      <dd data-testid="stats-readings-finished">{{ stats.readings_finished }}</dd>
      <dt>使ったお金（円）</dt>
      <dd data-testid="stats-spent">{{ stats.spent }}</dd>
    </dl>
  </section>
</template>
