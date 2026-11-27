import type { YMD } from './calendar'

export interface Product {
  id: string
  name: string
  /** 税抜き価格（円） */
  price: number
  /** 売る期間の始まりと終わり（"MM-DD"、両端の日を含む） */
  from?: string
  to?: string
}

export const TAX_PERCENT = 8

/** 税込み価格。1 円未満は切り捨て（整数で計算して誤差を避ける） */
export function priceWithTax(price: number): number {
  return Math.floor((price * (100 + TAX_PERCENT)) / 100)
}

export function formatYen(n: number): string {
  return String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ',')
}

export function formatPrice(price: number): string {
  return `${formatYen(priceWithTax(price))}円（税込）`
}

function monthDayKey(text: string): number {
  const [m, d] = text.split('-').map(Number)
  return m * 100 + d
}

/** 売る期間内か。年をまたぐ期間（from > to）にも対応。期間の指定がなければ通年。 */
export function isOnSale(p: Pick<Product, 'from' | 'to'>, date: YMD): boolean {
  const k = date.month * 100 + date.day
  const from = p.from ? monthDayKey(p.from) : undefined
  const to = p.to ? monthDayKey(p.to) : undefined
  if (from === undefined && to === undefined) return true
  if (from === undefined) return k <= to!
  if (to === undefined) return k >= from
  return from <= to ? k >= from && k <= to : k >= from || k <= to
}

export function productsOnSale(all: Product[], date: YMD): Product[] {
  return all.filter((p) => isOnSale(p, date))
}
