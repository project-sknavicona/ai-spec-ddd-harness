/** 円（整数）。受け付けるお支払い合計に使う。 */
export type Money = number

/** 「1,870 円（税込）」の書き方（3 桁ごとにコンマ）。 */
export function formatYen(yen: Money): string {
  return `${yen.toString().replace(/\B(?=(\d{3})+(?!\d))/g, ',')} 円（税込）`
}
