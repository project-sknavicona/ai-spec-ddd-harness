import type { Sale } from './types'

const NOW_RE = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2}))?$/

/** `?now=` の値を「日本時間の YYYY-MM-DDTHH:mm」にそろえる。正しくなければ null。 */
export function parseNow(value: unknown): string | null {
  if (typeof value !== 'string') return null
  const m = NOW_RE.exec(value)
  if (!m) return null
  const [y, mo, d, h, mi, s] = m.slice(1).map((x) => (x === undefined ? 0 : Number(x)))
  const t = new Date(Date.UTC(y, mo - 1, d, h, mi, s))
  if (
    t.getUTCFullYear() !== y ||
    t.getUTCMonth() !== mo - 1 ||
    t.getUTCDate() !== d ||
    t.getUTCHours() !== h ||
    t.getUTCMinutes() !== mi ||
    t.getUTCSeconds() !== s
  ) {
    return null
  }
  return value.slice(0, 16)
}

/** 今の日本時間（分まで）。 */
export function realJstNow(): string {
  return new Date(Date.now() + 9 * 3600 * 1000).toISOString().slice(0, 16)
}

/** 開始・終了とも、その分の終わりまで含む。いずれも日本時間の `YYYY-MM-DDTHH:mm`。 */
export function isOnSale(sale: Sale | undefined, nowMinute: string): boolean {
  if (!sale) return false
  return sale.from <= nowMinute && nowMinute <= sale.to
}
