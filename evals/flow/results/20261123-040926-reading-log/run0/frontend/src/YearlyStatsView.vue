<script setup lang="ts">
import { ref, watch } from 'vue'
import { yearlyStats, type YearlyStats } from './api'
import { errorMessage, MSG_YEAR } from './errors'
import { formatYen } from './format'

const year = ref(String(new Date().getFullYear()))
const stats = ref<YearlyStats | null>(null)
const message = ref('')
let latest = 0

// 年の欄が変わったら集計し直す。4 桁の整数でなければ、API を呼ばない。
watch(
  year,
  async (value) => {
    const seq = ++latest // 不正な年でも増やす（遅れて返った前の年の集計で、上書きしないため）
    if (!/^\d{4}$/.test(value)) {
      message.value = MSG_YEAR
      return
    }
    try {
      const result = await yearlyStats(Number(value))
      if (seq !== latest) return
      stats.value = result
      message.value = ''
    } catch (e) {
      if (seq !== latest) return
      message.value = errorMessage(e)
    }
  },
  { immediate: true },
)
</script>

<template>
  <section>
    <h2>年ごとの集計</h2>
    <label>年 <input v-model="year" inputmode="numeric" maxlength="4" data-testid="year" /></label>
    <p v-if="message" role="alert" data-testid="message">{{ message }}</p>
    <div v-if="stats">
      <p>読み終えた本 {{ stats.books_finished }} 冊</p>
      <p>読み終えた回数 {{ stats.readings_finished }} 回</p>
      <p>使った金額 {{ formatYen(stats.spent) }}</p>
    </div>
  </section>
</template>
