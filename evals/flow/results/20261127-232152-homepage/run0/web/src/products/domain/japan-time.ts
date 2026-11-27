export type MonthDay = { month: number; day: number }

const jstParts = new Intl.DateTimeFormat('en-CA', {
  timeZone: 'Asia/Tokyo',
  month: 'numeric',
  day: 'numeric',
})

/** 日本時間の今日の月日。文字列は、日本時間の日時（例：2026-12-14T10:00）としてそのまま読む。 */
export function toJapanDate(input: Date | string): MonthDay {
  if (typeof input === 'string') {
    const m = /^\d{4}-(\d{2})-(\d{2})/.exec(input)
    if (!m) throw new Error(`日時の形が正しくありません: ${input}`)
    return { month: Number(m[1]), day: Number(m[2]) }
  }
  const parts = jstParts.formatToParts(input)
  const get = (t: string) => Number(parts.find((p) => p.type === t)!.value)
  return { month: get('month'), day: get('day') }
}
