export type JapanDateTime = {
  year: number
  month: number
  day: number
  hour: number
  minute: number
  /** 0＝日曜 … 2＝火曜 … 3＝水曜 */
  weekday: number
}

const parts = new Intl.DateTimeFormat('en-US', {
  timeZone: 'Asia/Tokyo',
  year: 'numeric',
  month: 'numeric',
  day: 'numeric',
  hour: 'numeric',
  minute: 'numeric',
  hourCycle: 'h23',
})

const weekdayOf = (y: number, m: number, d: number) => new Date(Date.UTC(y, m - 1, d)).getUTCDay()

/** 日本時間の今の日時。文字列は、日本時間の日時（例：2026-12-14T10:00）としてそのまま読む。 */
export function toJapanDateTime(input: Date | string): JapanDateTime {
  if (typeof input === 'string') {
    const m = /^(\d{4})-(\d{2})-(\d{2})(?:T(\d{2}):(\d{2}))?/.exec(input)
    if (!m) throw new Error(`日時の形が正しくありません: ${input}`)
    const [year, month, day, hour, minute] = [m[1], m[2], m[3], m[4] ?? '0', m[5] ?? '0'].map(Number)
    return { year, month, day, hour, minute, weekday: weekdayOf(year, month, day) }
  }
  const get = (t: string) => Number(parts.formatToParts(input).find((p) => p.type === t)!.value)
  const [year, month, day, hour, minute] = [get('year'), get('month'), get('day'), get('hour'), get('minute')]
  return { year, month, day, hour, minute, weekday: weekdayOf(year, month, day) }
}
