// 値段。掲載価格（税抜）から、税込の表示の値を求める。
export type ListedPrice = number // 税抜の円（記事データの price）
export type Price = number // 税込の円（1 円未満切り捨て）

/** 掲載価格に消費税 10% を掛け、1 円未満を切り捨てる。整数で計算する（小数の誤差を避ける）。 */
export function toPrice(listed: ListedPrice): Price {
  return Math.floor((listed * 11) / 10)
}

/** 「52,800 円（税込）」の形。 */
export function formatPrice(price: Price): string {
  return `${price.toLocaleString('en-US')} 円（税込）`
}
