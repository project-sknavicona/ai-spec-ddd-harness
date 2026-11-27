/** 日本時間の日付・時刻まわりの計算。すべて「日本時間の壁時計」の値で扱う。 */

export interface YMD {
  year: number
  month: number
  day: number
}

export interface JstDateTime extends YMD {
  hour: number
  minute: number
}

const WEEKDAYS = ['日', '月', '火', '水', '木', '金', '土']

export function weekday(d: YMD): number {
  return new Date(Date.UTC(d.year, d.month - 1, d.day)).getUTCDay()
}

export function weekdayLabel(d: YMD): string {
  return WEEKDAYS[weekday(d)]
}

export function addDays(d: YMD, n: number): YMD {
  const t = new Date(Date.UTC(d.year, d.month - 1, d.day + n))
  return { year: t.getUTCFullYear(), month: t.getUTCMonth() + 1, day: t.getUTCDate() }
}

export function toIsoDate(d: YMD): string {
  const p = (n: number, w = 2) => String(n).padStart(w, '0')
  return `${p(d.year, 4)}-${p(d.month)}-${p(d.day)}`
}

/** 「12月14日（月）」 */
export function formatMonthDay(d: YMD): string {
  return `${d.month}月${d.day}日（${weekdayLabel(d)}）`
}

/** 「2026年12月19日（土）」 */
export function formatFullDate(d: YMD): string {
  return `${d.year}年${formatMonthDay(d)}`
}

/** 実際の時刻（エポックミリ秒）を日本時間に直す */
export function fromEpoch(ms: number): JstDateTime {
  const t = new Date(ms + 9 * 3600 * 1000)
  return {
    year: t.getUTCFullYear(),
    month: t.getUTCMonth() + 1,
    day: t.getUTCDate(),
    hour: t.getUTCHours(),
    minute: t.getUTCMinutes(),
  }
}

/** `2026-12-14T10:00`（日本時間）を読む。日付だけでもよい。読めなければ null。 */
export function parseJst(text: unknown): JstDateTime | null {
  if (typeof text !== 'string') return null
  const m = /^(\d{4})-(\d{2})-(\d{2})(?:[T ](\d{2}):(\d{2})(?::\d{2}(?:\.\d+)?)?)?$/.exec(text.trim())
  if (!m) return null
  const [year, month, day, hour, minute] = [m[1], m[2], m[3], m[4] ?? '0', m[5] ?? '0'].map(Number)
  if (hour > 23 || minute > 59) return null
  const back = addDays({ year, month, day }, 0)
  if (back.year !== year || back.month !== month || back.day !== day) return null
  return { year, month, day, hour, minute }
}

/** 定休日：毎週火曜、毎月第 3 水曜（15〜21 日の水曜）、12/31〜1/3。祝日は関係ない。 */
export function isClosedDay(d: YMD): boolean {
  const w = weekday(d)
  if (w === 2) return true
  if (w === 3 && d.day >= 15 && d.day <= 21) return true
  if (d.month === 12 && d.day === 31) return true
  if (d.month === 1 && d.day <= 3) return true
  return false
}

/** d より後で、最初の営業日 */
export function nextBusinessDay(d: YMD): YMD {
  let n = addDays(d, 1)
  while (isClosedDay(n)) n = addDays(n, 1)
  return n
}

/** 受付日の翌営業日を 1 日目として、3 営業日目 */
export function replyByDate(received: YMD, businessDays = 3): YMD {
  let d: YMD = { year: received.year, month: received.month, day: received.day }
  for (let i = 0; i < businessDays; i++) d = nextBusinessDay(d)
  return d
}
