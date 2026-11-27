/** 値オブジェクト Money：円、小数なし、1 円未満は切り捨て。 */
export type Money = number

const TAX_PERCENT = 8

/** 税抜価格から税込価格を求める。浮動小数点を使わず、整数で計算し、1 円未満を切り捨てる。 */
export function priceIncludingTax(excludingTax: Money): Money {
  return Math.floor((excludingTax * (100 + TAX_PERCENT)) / 100)
}

/** 「1,620 円（税込）」の形にする。 */
export function formatPrice(includingTax: Money): string {
  return `${includingTax.toLocaleString('en-US')} 円（税込）`
}
