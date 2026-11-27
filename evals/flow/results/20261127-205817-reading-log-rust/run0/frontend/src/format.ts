/** 金額は、3 桁ごとのコンマと「円」を付けて書く。例：1,500 円 */
export function yen(amount: number): string {
  return `${amount.toLocaleString('en-US')} 円`
}
