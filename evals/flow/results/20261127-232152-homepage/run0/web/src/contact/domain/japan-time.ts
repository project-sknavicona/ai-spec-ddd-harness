export type JapanDate = { year: number; month: number; day: number }

const parts = new Intl.DateTimeFormat('en-US', { timeZone: 'Asia/Tokyo', year: 'numeric', month: 'numeric', day: 'numeric' })

/** 日本時間の暦の日。文字列は、日本時間の日時（例：2026-12-14T10:00）としてそのまま読む。 */
export function toJapanDate(input: Date | string): JapanDate {
  if (typeof input === 'string') {
    const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(input)
    if (!m) throw new Error(`日時の形が正しくありません: ${input}`)
    return { year: Number(m[1]), month: Number(m[2]), day: Number(m[3]) }
  }
  const all = parts.formatToParts(input)
  const get = (t: string) => Number(all.find((p) => p.type === t)!.value)
  return { year: get('year'), month: get('month'), day: get('day') }
}
