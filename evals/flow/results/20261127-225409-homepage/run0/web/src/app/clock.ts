// 日本時間の日時（YYYY-MM-DDTHH:mm）
export type Instant = string

const NOW_FORM = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})$/

// URL の now は、存在する日時で YYYY-MM-DDTHH:mm の形のときだけ使う
export function parseNow(value: unknown): string | null {
  if (typeof value !== 'string') return null
  const hit = NOW_FORM.exec(value)
  if (!hit) return null
  const [y, m, d, hh, mm] = hit.slice(1).map(Number)
  const date = new Date(Date.UTC(y, m - 1, d, hh, mm))
  const same =
    date.getUTCFullYear() === y && date.getUTCMonth() === m - 1 && date.getUTCDate() === d &&
    date.getUTCHours() === hh && date.getUTCMinutes() === mm
  return same ? value : null
}

// 実際の今を、日本時間の YYYY-MM-DDTHH:mm にする
export function realNowInTokyo(at: Date = new Date()): string {
  const p = new Intl.DateTimeFormat('sv-SE', {
    timeZone: 'Asia/Tokyo', year: 'numeric', month: '2-digit', day: '2-digit',
    hour: '2-digit', minute: '2-digit', hourCycle: 'h23',
  }).format(at)
  return p.replace(' ', 'T')
}

// 今の日時：URL の now があれば（確認用だけ）それ、無ければ実際の今
export class Clock {
  constructor(private readonly devMode: boolean = import.meta.env.DEV) {}
  now(nowParam: unknown): Instant {
    return (this.devMode ? parseNow(nowParam) : null) ?? realNowInTokyo()
  }
}

export function currentInstant(nowParam: unknown, devMode: boolean = import.meta.env.DEV): Instant {
  return new Clock(devMode).now(nowParam)
}
