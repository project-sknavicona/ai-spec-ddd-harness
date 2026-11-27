import raw from '../../content/products.json'
import type { JstDate } from './jst'

export interface Product {
  id: string
  name: string
  price: number // 税抜き
  from?: string // MM-DD
  to?: string // MM-DD（この日も売る）
}

export const TAX_PERCENT = 8

export const products = raw as Product[]

/** 税込み価格。1 円未満切り捨て。 */
export function priceWithTax(price: number): number {
  return Math.floor((price * (100 + TAX_PERCENT)) / 100)
}

/** 例：1,620円（税込） */
export function formatPrice(price: number): string {
  const n = priceWithTax(price)
  return `${String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ',')}円（税込）`
}

export function isOnSale(p: Product, d: JstDate): boolean {
  if (!p.from || !p.to) return true
  const md = `${String(d.month).padStart(2, '0')}-${String(d.day).padStart(2, '0')}`
  return p.from <= p.to ? md >= p.from && md <= p.to : md >= p.from || md <= p.to
}

export function productsOn(d: JstDate, list: Product[] = products): Product[] {
  return list.filter((p) => isOnSale(p, d))
}
