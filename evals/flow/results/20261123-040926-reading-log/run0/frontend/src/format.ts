// 金額を「1,500円」の形にする。
export function formatYen(n: number): string {
  return `${String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ',')}円`
}
