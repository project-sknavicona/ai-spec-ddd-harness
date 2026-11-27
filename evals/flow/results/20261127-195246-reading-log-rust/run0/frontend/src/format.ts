// 画面に出す書き方。日付は「2026年3月5日」、金額は「1,500 円」。

export function formatDate(iso: string): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso)
  if (!m) return iso
  return `${Number(m[1])}年${Number(m[2])}月${Number(m[3])}日`
}

export function formatYen(yen: number): string {
  return `${Math.trunc(yen).toLocaleString('en-US')} 円`
}
