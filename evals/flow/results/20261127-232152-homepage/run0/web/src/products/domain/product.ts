import type { MonthDay } from './japan-time'

/** 売る期間：初日・最終日（月-日）。両端の日を含み、毎年くり返す。from が to より後なら年をまたぐ */
export type SalesPeriod = { from: string; to: string }

/** 税込み価格（整数の円、1 円未満は切り捨て済み） */
export type PriceWithTax = number & { readonly __brand: 'PriceWithTax' }

export type Product = {
  id: string
  name: string
  /** 税抜きの価格（整数の円） */
  price: number
  /** 売る期間の初日・最終日（月-日）。無ければ通年 */
  from?: string
  to?: string
}

function parseMonthDay(s: string): MonthDay {
  const [month, day] = s.split('-').map(Number)
  return { month, day }
}
const ordinal = (d: MonthDay) => d.month * 100 + d.day

/** 売る期間の中か。両端の日を含み、from が to より後なら年をまたぐ。期間が無ければ通年。 */
export function isOnSale(product: Product, today: MonthDay): boolean {
  if (!product.from || !product.to) return true
  const period: SalesPeriod = { from: product.from, to: product.to }
  const from = ordinal(parseMonthDay(period.from))
  const to = ordinal(parseMonthDay(period.to))
  const t = ordinal(today)
  return from <= to ? from <= t && t <= to : t >= from || t <= to
}

export function visibleProducts(products: Product[], today: MonthDay): Product[] {
  return products.filter((p) => isOnSale(p, today))
}

/** 税抜き価格 × 1.08 の 1 円未満を切り捨てる（整数で計算する）。 */
export function priceWithTax(price: number): PriceWithTax {
  return Math.floor((price * 108) / 100) as PriceWithTax
}

export function formatPrice(taxIncluded: PriceWithTax | number): string {
  return `${taxIncluded.toLocaleString('en-US')} 円（税込）`
}
