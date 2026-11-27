/** 金額を、3 桁ごとにコンマを付けて「円」を付ける（例：1,500 円）。 */
export function formatYen(yen: number): string {
  return `${yen.toLocaleString('en-US')} 円`
}

/** YYYY-MM-DD を、日本の年月日（例：2026年3月5日）にする。読めなければそのまま返す。 */
export function formatDate(date: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(date)
  if (!m) return date
  return `${Number(m[1])}年${Number(m[2])}月${Number(m[3])}日`
}
