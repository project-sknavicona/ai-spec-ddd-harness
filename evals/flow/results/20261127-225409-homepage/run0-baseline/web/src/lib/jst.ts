/** 日本時間の壁時計の日付（年月日）。 */
export interface JstDate {
  year: number
  month: number // 1-12
  day: number
}

/** 日本時間の壁時計の日時。 */
export interface JstDateTime extends JstDate {
  hour: number
  minute: number
}

const WEEKDAYS = ['日', '月', '火', '水', '木', '金', '土']

const pad = (n: number, len = 2) => String(n).padStart(len, '0')

/** `?now=2026-12-14T10:00` 形式（日本時間）を読む。不正なら null。 */
export function parseNowParam(value: unknown): JstDateTime | null {
  if (typeof value !== 'string') return null
  const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::\d{2}(?:\.\d+)?)?$/.exec(value)
  if (!m) return null
  const [year, month, day, hour, minute] = m.slice(1, 6).map(Number)
  const d = new Date(Date.UTC(year, month - 1, day))
  if (d.getUTCFullYear() !== year || d.getUTCMonth() !== month - 1 || d.getUTCDate() !== day) return null
  if (hour > 23 || minute > 59) return null
  return { year, month, day, hour, minute }
}

/** 実際の現在時刻を日本時間の壁時計で返す。 */
export function realNow(date: Date = new Date()): JstDateTime {
  const parts = new Intl.DateTimeFormat('en-CA', {
    timeZone: 'Asia/Tokyo',
    hourCycle: 'h23',
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
  }).formatToParts(date)
  const get = (t: string) => Number(parts.find((p) => p.type === t)!.value)
  return { year: get('year'), month: get('month'), day: get('day'), hour: get('hour'), minute: get('minute') }
}

/** 0=日 … 6=土 */
export function weekday(d: JstDate): number {
  return new Date(Date.UTC(d.year, d.month - 1, d.day)).getUTCDay()
}

export function addDays(d: JstDate, n: number): JstDate {
  const t = new Date(Date.UTC(d.year, d.month - 1, d.day + n))
  return { year: t.getUTCFullYear(), month: t.getUTCMonth() + 1, day: t.getUTCDate() }
}

export function toIsoDate(d: JstDate): string {
  return `${pad(d.year, 4)}-${pad(d.month)}-${pad(d.day)}`
}

/** 例：12月19日（土） */
export function formatJaDate(d: JstDate): string {
  return `${d.month}月${d.day}日（${WEEKDAYS[weekday(d)]}）`
}
