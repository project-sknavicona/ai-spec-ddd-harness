<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { api, run } from '../api'
import { yen } from '../format'

type Stats = { year: number; books_finished: number; readings_finished: number; spent: number }

// 年の入力の初めの値は、今日の年。
const year = ref<number | string>(new Date().getFullYear())
const stats = ref<Stats | null>(null)

async function show() {
  const res = await run(() => api<Stats>('GET', `/api/stats/yearly?year=${year.value}`))
  // 失敗したときは、前の年の結果を残さない（集計せず、知らせだけを出す）。
  stats.value = res.ok ? res.value : null
}

onMounted(show)
</script>

<template>
  <h1>年ごとの集計</h1>

  <section class="card">
    <form class="inline-form" novalidate @submit.prevent="show">
      <label>年<input v-model="year" type="number" min="1" max="9999" step="1" data-testid="stats-year" /></label>
      <button type="submit" data-testid="stats-submit">集計を出す</button>
    </form>
  </section>

  <section v-if="stats" class="card">
    <h2>{{ stats.year }} 年</h2>
    <dl class="stats">
      <div><dt>読み終えた本</dt><dd><span data-testid="stats-books-finished">{{ stats.books_finished }}</span> 冊</dd></div>
      <div><dt>読み終えた回数</dt><dd><span data-testid="stats-readings-finished">{{ stats.readings_finished }}</span> 回</dd></div>
      <div><dt>使ったお金</dt><dd data-testid="stats-spent">{{ yen(stats.spent) }}</dd></div>
    </dl>
  </section>
</template>
