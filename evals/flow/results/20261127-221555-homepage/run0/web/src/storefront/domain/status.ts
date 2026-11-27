import { addDays, weekday, type Jst } from './jst'

export type OpenStatus = 'open' | 'closed_hours' | 'closed_day'

// 営業時間：8:00 以上 18:00 未満
export interface BusinessHours {
  readonly open: string
  readonly close: string
}
export const BUSINESS_HOURS: BusinessHours = { open: '08:00', close: '18:00' }
export const OPEN_TIME = BUSINESS_HOURS.open
export const CLOSE_TIME = BUSINESS_HOURS.close

// 営業カレンダー：データファイル（臨時休業の日付）を持つ
export interface BusinessCalendar {
  readonly closedExtra: readonly string[]
}

// 営業カレンダー：毎週火曜、毎月の第 3 水曜（15〜21 日の水曜）、12/31〜1/3、臨時休業
export function isClosedDay(date: string, closedExtra: readonly string[]): boolean {
  const wd = weekday(date)
  const [, m, d] = date.split('-').map(Number)
  if (wd === 2) return true
  if (wd === 3 && d >= 15 && d <= 21) return true
  if ((m === 12 && d === 31) || (m === 1 && d <= 3)) return true
  return closedExtra.includes(date)
}

export function openStatus(now: Jst, closedExtra: readonly string[]): OpenStatus {
  if (isClosedDay(now.date, closedExtra)) return 'closed_day'
  return now.time >= OPEN_TIME && now.time < CLOSE_TIME ? 'open' : 'closed_hours'
}

// 営業時間外・本日休業のときの、次に営業する日時
export function nextOpen(now: Jst, closedExtra: readonly string[]): { date: string; time: string } {
  let date = now.date
  if (isClosedDay(date, closedExtra) || now.time >= CLOSE_TIME) {
    date = addDays(date, 1)
    while (isClosedDay(date, closedExtra)) date = addDays(date, 1)
  }
  return { date, time: OPEN_TIME }
}
