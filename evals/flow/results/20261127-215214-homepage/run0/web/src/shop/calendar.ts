import type { JstDateTime } from './jst'

export type OpenKind = 'open' | 'outside' | 'closed'

export interface NextOpening {
  month: number
  day: number
  weekday: string
}

export interface OpenStatusResult {
  kind: OpenKind
  /** 営業中でないときだけ付く、次に営業する日（8:00 から）。 */
  next?: NextOpening
}

const WEEKDAYS = ['日', '月', '火', '水', '木', '金', '土']
const OPEN_MINUTE = 8 * 60
const CLOSE_MINUTE = 18 * 60

interface Ymd {
  year: number
  month: number
  day: number
}

function dayOfWeek({ year, month, day }: Ymd): number {
  return new Date(Date.UTC(year, month - 1, day)).getUTCDay()
}

function addDays({ year, month, day }: Ymd, n: number): Ymd {
  const d = new Date(Date.UTC(year, month - 1, day + n))
  return { year: d.getUTCFullYear(), month: d.getUTCMonth() + 1, day: d.getUTCDate() }
}

/** 定休日：毎週火曜日と、毎月第 3 水曜日（15〜21 日の水曜日）。祝日は関係ない。 */
export function isRegularHoliday(date: Ymd): boolean {
  const w = dayOfWeek(date)
  return w === 2 || (w === 3 && date.day >= 15 && date.day <= 21)
}

/** 年末年始休み：12 月 31 日から 1 月 3 日まで。 */
export function isNewYearBreak({ month, day }: Ymd): boolean {
  return (month === 12 && day === 31) || (month === 1 && day <= 3)
}

/** 休業日：定休日と年末年始休みの和。 */
export function isClosedDate(date: Ymd): boolean {
  return isRegularHoliday(date) || isNewYearBreak(date)
}

function nextOpening(from: Ymd): NextOpening {
  let d = from
  while (isClosedDate(d)) d = addDays(d, 1)
  return { month: d.month, day: d.day, weekday: WEEKDAYS[dayOfWeek(d)] }
}

/** 今日の店の状態。営業中は 8:00 以上 18:00 未満で、休業日でないとき。 */
export function openStatus(now: JstDateTime): OpenStatusResult {
  const today: Ymd = { year: now.year, month: now.month, day: now.day }
  if (isClosedDate(today)) return { kind: 'closed', next: nextOpening(addDays(today, 1)) }
  const minutes = now.hour * 60 + now.minute
  if (minutes < OPEN_MINUTE) return { kind: 'outside', next: nextOpening(today) }
  if (minutes >= CLOSE_MINUTE) return { kind: 'outside', next: nextOpening(addDays(today, 1)) }
  return { kind: 'open' }
}

/** 集約 ShopCalendar：休業日と営業時間の決まりを持つ。 */
export class ShopCalendar {
  isClosedDate(date: Ymd): boolean {
    return isClosedDate(date)
  }

  openStatus(now: JstDateTime): OpenStatusResult {
    return openStatus(now)
  }
}
