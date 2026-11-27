<script setup lang="ts">
import { ref } from 'vue'
import type { Api, YearlyStats } from '../api'

const props = defineProps<{ api: Api }>()

const year = ref('')
const stats = ref<YearlyStats | null>(null)
const message = ref('')

async function load() {
  message.value = ''
  try {
    stats.value = await props.api.yearly(year.value)
  } catch {
    message.value = '集計を取得できませんでした'
  }
}
</script>

<template>
  <section>
    <h2>年ごとの集計</h2>
    <form @submit.prevent="load">
      <label>年 <input v-model="year" data-testid="year" /></label>
      <button type="submit" data-testid="load">集計する</button>
    </form>
    <p v-if="message" role="alert" data-testid="message">{{ message }}</p>
    <ul v-if="stats">
      <li>読み終えた本 {{ stats.books_finished }} 冊</li>
      <li>読み終えた記録 {{ stats.readings_finished }} 件</li>
      <li>使った金額 {{ stats.spent.toLocaleString('en-US') }} 円</li>
    </ul>
  </section>
</template>
