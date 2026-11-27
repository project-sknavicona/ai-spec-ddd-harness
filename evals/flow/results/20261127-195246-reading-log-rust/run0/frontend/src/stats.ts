import { request } from './api'

export interface YearlyStats {
  year: number
  books_finished: number
  readings_finished: number
  spent: number
}

export const getYearlyStats = (year: string) =>
  request<YearlyStats>('GET', `/api/stats/yearly?year=${encodeURIComponent(year)}`)

/** 日本時間（UTC+9）の今日の年。ブラウザーの時刻帯に関わらず、同じ年になる。 */
export function currentYearJst(now: Date = new Date()): number {
  return new Date(now.getTime() + 9 * 60 * 60 * 1000).getUTCFullYear()
}
