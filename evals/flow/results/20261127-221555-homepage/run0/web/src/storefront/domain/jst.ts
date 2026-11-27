// 日本時間の日付（YYYY-MM-DD）と時刻（HH:mm）。ブラウザの時間帯には依存しない。
export interface Jst {
  date: string
  time: string
}

const WEEK = ['日', '月', '火', '水', '木', '金', '土']

export function parseJst(s: string): Jst | null {
  const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})$/.exec(s)
  if (!m) return null
  const [y, mo, d, h, mi] = m.slice(1).map(Number)
  if (h > 23 || mi > 59) return null
  const probe = new Date(Date.UTC(y, mo - 1, d))
  if (probe.getUTCFullYear() !== y || probe.getUTCMonth() !== mo - 1 || probe.getUTCDate() !== d) return null
  return { date: `${m[1]}-${m[2]}-${m[3]}`, time: `${m[4]}:${m[5]}` }
}

export function jstFromInstant(instant: Date): Jst {
  const shifted = new Date(instant.getTime() + 9 * 60 * 60 * 1000)
  const iso = shifted.toISOString()
  return { date: iso.slice(0, 10), time: iso.slice(11, 16) }
}

export function weekday(date: string): number {
  const [y, m, d] = date.split('-').map(Number)
  return new Date(Date.UTC(y, m - 1, d)).getUTCDay()
}

export function addDays(date: string, n: number): string {
  const [y, m, d] = date.split('-').map(Number)
  return new Date(Date.UTC(y, m - 1, d + n)).toISOString().slice(0, 10)
}

// 例：12月17日（木）8:00
export function formatJa(date: string, time: string): string {
  const [, m, d] = date.split('-').map(Number)
  const [h, mi] = time.split(':')
  return `${m}月${d}日（${WEEK[weekday(date)]}）${Number(h)}:${mi}`
}
