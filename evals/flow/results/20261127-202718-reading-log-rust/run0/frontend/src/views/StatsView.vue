<script setup lang="ts">
import { ref } from 'vue'
import { ApiError, getYearlyStats, type YearlyStats } from '../api'
import { formatYen } from '../format'
import { clearError, showError } from '../state'

const year = ref<string | number>(new Date().getFullYear())
const stats = ref<YearlyStats | null>(null)

async function submit() {
  clearError()
  try {
    stats.value = await getYearlyStats(year.value)
  } catch (e) {
    stats.value = null
    showError(e instanceof ApiError ? e.message : '操作できませんでした')
  }
}
</script>

<template>
  <section>
    <h1>年ごとの集計</h1>
    <form class="card form" @submit.prevent="submit">
      <label>年 <input v-model="year" data-testid="stats-year" type="number" /></label>
      <button type="submit" data-testid="stats-submit">集計を出す</button>
    </form>
    <dl v-if="stats" class="card stats">
      <dt>{{ stats.year }}年に読み終えた本</dt>
      <dd data-testid="stats-books-finished">{{ stats.books_finished }} 冊</dd>
      <dt>{{ stats.year }}年に読み終えた回数</dt>
      <dd data-testid="stats-readings-finished">{{ stats.readings_finished }} 回</dd>
      <dt>{{ stats.year }}年に使ったお金</dt>
      <dd data-testid="stats-spent">{{ formatYen(stats.spent) }}</dd>
    </dl>
  </section>
</template>
