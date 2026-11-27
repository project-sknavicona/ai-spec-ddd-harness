import type { JapanDateTime } from './japan-time'

/** 営業日：定休日と年末年始を除く日。祝日は関係なく、曜日で決める。 */
export type BusinessDay = { year: number; month: number; day: number }

/** 営業中：営業日で、日本時間の 8:00 以上 18:00 未満。 */
export type OpenNow = boolean

export type OpenStatus = '営業中' | '営業時間外' | '本日休業'

/** 店：営業時間（開店・閉店の時刻）と、休みの決まりを持つ。 */
export type Shop = { opensAt: '8:00'; closesAt: '18:00' }
export const SHOP: Shop = { opensAt: '8:00', closesAt: '18:00' }

export const OPEN_MINUTES = 8 * 60
export const CLOSE_MINUTES = 18 * 60

/** 毎週火曜日と、毎月の第 3 水曜日（15〜21 日の水曜）。 */
export function isRegularHoliday(t: JapanDateTime): boolean {
  return t.weekday === 2 || (t.weekday === 3 && t.day >= 15 && t.day <= 21)
}

/** 12 月 31 日から 1 月 3 日まで。 */
export function isYearEndHoliday(t: JapanDateTime): boolean {
  return (t.month === 12 && t.day === 31) || (t.month === 1 && t.day <= 3)
}

export function isBusinessDay(t: JapanDateTime): boolean {
  return !isRegularHoliday(t) && !isYearEndHoliday(t)
}

/** 休みの日は時刻にかかわらず「本日休業」。定休日と年末年始が重なっても同じ。 */
export function openStatus(t: JapanDateTime): OpenStatus {
  if (!isBusinessDay(t)) return '本日休業'
  const minutes = t.hour * 60 + t.minute
  const openNow: OpenNow = minutes >= OPEN_MINUTES && minutes < CLOSE_MINUTES
  return openNow ? '営業中' : '営業時間外'
}
