import { ref } from 'vue'
import { yearlyStats } from '../api/client'
import type { YearlyStats } from '../api/types'
import { describeError } from '../messages'

const NEED_YEAR = '年を入れてください'

// 年ごとの集計画面の状態と操作。集計は API が計算するので、画面は表示するだけ。
export function useStats() {
  const year = ref('')
  const stats = ref<YearlyStats | null>(null)
  const message = ref(NEED_YEAR)
  // 年の入力欄の change と、表示ボタンの送信が続けて起きても、同じ年を二重に求めない
  let inFlight: string | null = null

  async function load() {
    const y = year.value
    if (y === '') {
      stats.value = null
      message.value = NEED_YEAR
      return
    }
    if (inFlight === y) return
    inFlight = y
    try {
      const result = await yearlyStats(y)
      stats.value = result
      message.value = ''
    } catch (err) {
      stats.value = null
      message.value = describeError(err, 'stats')
    } finally {
      inFlight = null
    }
  }

  return { year, stats, message, load }
}
