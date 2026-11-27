<script setup lang="ts">
import { ref } from 'vue'
import { getYearly, type YearlySummary } from '../api/client'

const year = ref(String(new Date().getFullYear()))
const summary = ref<YearlySummary | null>(null)
const message = ref('')

async function show() {
  message.value = ''
  const y = year.value.trim()
  if (!/^[0-9]{1,4}$/.test(y) || Number(y) < 1) {
    message.value = '年は 1〜9999 の整数で入力してください'
    return
  }
  try {
    summary.value = await getYearly(Number(y))
  } catch {
    message.value = '集計を取得できませんでした'
  }
}
</script>

<template>
  <section>
    <h2>年ごとの集計</h2>
    <p v-if="message" role="alert">{{ message }}</p>
    <form @submit.prevent="show">
      <label>年 <input name="year" v-model="year" inputmode="numeric" /></label>
      <button type="submit">集計を見る</button>
    </form>
    <table v-if="summary">
      <caption>{{ summary.year }}年</caption>
      <tbody>
        <tr><th>支出額</th><td>{{ summary.spent }}円</td></tr>
        <tr><th>読了記録数</th><td>{{ summary.readings_finished }}</td></tr>
        <tr><th>読了冊数</th><td>{{ summary.books_finished }}</td></tr>
      </tbody>
    </table>
  </section>
</template>
