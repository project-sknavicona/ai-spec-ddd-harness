<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { api, messageOf, type YearlyStats } from '../api'
import { currentYearJst, formatYen } from '../format'

const year = ref<number | string>(currentYearJst())
const stats = ref<YearlyStats | null>(null)
const error = ref('')

async function show() {
  error.value = ''
  try {
    stats.value = await api.yearlyStats(year.value === '' ? undefined : Number(year.value))
  } catch (e) {
    error.value = messageOf(e)
  }
}

onMounted(show)
</script>

<template>
  <section>
    <h2>年ごとの集計</h2>
    <p v-if="error" class="error" role="alert" data-testid="error-message">{{ error }}</p>

    <form class="card inline-form" @submit.prevent="show">
      <label>年<input v-model="year" type="number" data-testid="stats-year" /></label>
      <button type="submit" data-testid="stats-submit">集計を出す</button>
    </form>

    <dl v-if="stats" class="card stats">
      <div>
        <dt>使ったお金</dt>
        <dd data-testid="stats-spent">{{ formatYen(stats.spent) }}</dd>
      </div>
      <div>
        <dt>読み終えた本</dt>
        <dd data-testid="stats-books-finished">{{ stats.books_finished }} 冊</dd>
      </div>
      <div>
        <dt>読み終えた回数</dt>
        <dd data-testid="stats-readings-finished">{{ stats.readings_finished }} 回</dd>
      </div>
    </dl>
  </section>
</template>
