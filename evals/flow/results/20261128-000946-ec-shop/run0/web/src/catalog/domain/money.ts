/** 円（整数）。税込みの値段などに使う。 */
export type Money = number

/** 消費税率（10%）。計算は整数で行い、誤差を避ける。 */
const TAX_PERCENT = 110

/** 税抜きの値段から、税込みの 1 点の値段を求める（1 円未満は切り捨て）。 */
export function taxIncluded(taxExcluded: Money): Money {
  return Math.floor((taxExcluded * TAX_PERCENT) / 100)
}

/** 「8,580 円」のように 3 桁ごとにコンマを付ける。 */
export function formatNumber(yen: Money): string {
  return yen.toString().replace(/\B(?=(\d{3})+(?!\d))/g, ',')
}

/** 「8,580 円（税込）」の書き方。 */
export function formatYen(taxIncludedYen: Money): string {
  return `${formatNumber(taxIncludedYen)} 円（税込）`
}
