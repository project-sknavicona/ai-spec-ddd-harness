import { addDays, weekday, type JstDate, type JstDateTime } from './jst'

export const SHOP = {
  name: 'こむぎ堂',
  address: '架空県こむぎ市中央 1-2-3',
  phone: '000-0000-0000',
  openHour: 8,
  closeHour: 18,
} as const

export type OpenStatus = 'open' | 'off-hours' | 'closed'

export const STATUS_LABEL: Record<OpenStatus, string> = {
  open: '営業中',
  'off-hours': '営業時間外',
  closed: '本日休業',
}

/** 定休日か。毎週火曜、毎月第3水曜（15〜21日の水曜）、12/31〜1/3。祝日は関係なし。 */
export function isClosedDay(d: JstDate): boolean {
  const wd = weekday(d)
  if (wd === 2) return true
  if (wd === 3 && d.day >= 15 && d.day <= 21) return true
  if (d.month === 12 && d.day === 31) return true
  if (d.month === 1 && d.day <= 3) return true
  return false
}

/** 8:00 ちょうどから営業、18:00 ちょうどは閉店。 */
export function openStatus(now: JstDateTime): OpenStatus {
  if (isClosedDay(now)) return 'closed'
  const minutes = now.hour * 60 + now.minute
  return minutes >= SHOP.openHour * 60 && minutes < SHOP.closeHour * 60 ? 'open' : 'off-hours'
}

/** 指定日より後で最初の営業日。 */
export function nextBusinessDay(d: JstDate): JstDate {
  let cur = addDays(d, 1)
  while (isClosedDay(cur)) cur = addDays(cur, 1)
  return cur
}

/** 返信の目安：受付日の翌営業日を 1 日目として 3 営業日目。 */
export function replyByDate(received: JstDate): JstDate {
  let cur: JstDate = received
  for (let i = 0; i < 3; i++) cur = nextBusinessDay(cur)
  return cur
}
