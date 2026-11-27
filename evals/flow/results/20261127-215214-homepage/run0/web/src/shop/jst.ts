/** 日本時間の日付と時刻（時計の読み取り値）。 */
export interface JstDateTime {
  year: number
  month: number
  day: number
  hour: number
  minute: number
}

const PATTERN = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?$/

/** 「2026-12-14T10:00」の形（秒は付いてもよい）を、日本時間として読む。読めなければ undefined。 */
export function parseJst(text: string): JstDateTime | undefined {
  const m = PATTERN.exec(text)
  if (!m) return undefined
  const [year, month, day, hour, minute] = m.slice(1, 6).map(Number)
  const date = new Date(Date.UTC(year, month - 1, day))
  const valid =
    date.getUTCFullYear() === year && date.getUTCMonth() === month - 1 && date.getUTCDate() === day
  if (!valid || hour > 23 || minute > 59) return undefined
  return { year, month, day, hour, minute }
}

/** 実際の時刻（絶対時刻）を、日本時間の読み取り値にする。実行環境の時間帯には依らない。 */
export function toJst(instant: Date): JstDateTime {
  const shifted = new Date(instant.getTime() + 9 * 60 * 60 * 1000)
  return {
    year: shifted.getUTCFullYear(),
    month: shifted.getUTCMonth() + 1,
    day: shifted.getUTCDate(),
    hour: shifted.getUTCHours(),
    minute: shifted.getUTCMinutes(),
  }
}
