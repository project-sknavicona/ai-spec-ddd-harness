<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { currentYearJst, getYearlyStats, type YearlyStats } from '../stats'
import { formatYen } from '../format'
import { clearError, showError } from '../error'

const year = ref(String(currentYearJst()))
const stats = ref<YearlyStats | null>(null)

const isEmpty = computed(
  () => stats.value !== null && stats.value.readings_finished === 0 && stats.value.spent === 0,
)

async function load() {
  try {
    stats.value = await getYearlyStats(year.value)
    clearError()
  } catch (e) {
    stats.value = null
    showError(e)
  }
}

onMounted(load)
</script>

<template>
  <section class="card">
    <h2 class="section-title">年ごとの集計</h2>
    <form class="inline-form" @submit.prevent="load">
      <label class="field">
        <span>年</span>
        <input v-model="year" type="number" data-testid="stats-year" />
      </label>
      <button type="submit" class="button primary" data-testid="stats-submit">集計を出す</button>
    </form>
  </section>

  <section v-if="stats" class="card">
    <h3 class="section-title">{{ stats.year }} 年</h3>
    <p v-if="isEmpty" class="empty" data-testid="stats-empty">この年の記録はありません。</p>
    <dl class="meta stats">
      <dt>読み終えた本の数</dt>
      <dd data-testid="stats-books-finished">{{ stats.books_finished }}</dd>
      <dt>読み終えた回数</dt>
      <dd data-testid="stats-readings-finished">{{ stats.readings_finished }}</dd>
      <dt>使ったお金</dt>
      <dd data-testid="stats-spent">{{ formatYen(stats.spent) }}</dd>
    </dl>
  </section>
</template>
