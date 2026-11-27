/** "2026-03-05" を「2026年3月5日」の形にする（月日は 0 を付けない）。 */
export function formatDate(iso: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso)
  if (!m) return iso
  return `${Number(m[1])}年${Number(m[2])}月${Number(m[3])}日`
}

/** 1500 を「1,500 円」の形にする。 */
export function formatYen(yen: number): string {
  return `${yen.toLocaleString('en-US')} 円`
}

/** 今年（日本時間）。 */
export function currentYearJst(now: number = Date.now()): number {
  return new Date(now + 9 * 3600 * 1000).getUTCFullYear()
}
