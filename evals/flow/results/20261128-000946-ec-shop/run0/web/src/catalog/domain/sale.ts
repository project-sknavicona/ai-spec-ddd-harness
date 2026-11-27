export interface Sale {
  price: number // 税抜き
  from: string // 日本時間 YYYY-MM-DDTHH:mm
  to: string // 日本時間。この分の終わりまでがセール中
}

const MINUTE = 60_000
const JST_OFFSET = 9 * 60 * MINUTE

/** 日本時間の日時（オフセットなし）を、ミリ秒に直す。秒は付けても付けなくてもよい。 */
export function parseJst(text: string): number {
  const m = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?$/.exec(text.trim())
  if (!m) return NaN
  const [, y, mo, d, h, mi, s] = m
  return Date.UTC(+y, +mo - 1, +d, +h, +mi, s ? +s : 0) - JST_OFFSET
}

/** 開始日時を含み、終了日時の分の終わり（その分の 59 秒）まで。 */
export function isOnSale(sale: Sale, now: string): boolean {
  const t = parseJst(now)
  if (Number.isNaN(t)) return false
  return parseJst(sale.from) <= t && t < parseJst(sale.to) + MINUTE
}
