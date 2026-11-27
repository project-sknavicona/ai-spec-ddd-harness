import type { Product } from './types'
import { isOnSale } from './time'

export const TAX_PERCENT = 10
export const FREE_SHIPPING_FROM = 5500
export const SHIPPING_FEE = 550

/** 税抜き → 税込。1 円未満は切り捨て（整数で計算して誤差を避ける）。 */
export function withTax(price: number): number {
  return Math.floor((price * (100 + TAX_PERCENT)) / 100)
}

export type UnitPrice = { current: number; original: number; onSale: boolean }

/** 1 点あたりの税込の値段。 */
export function unitPrice(product: Product, nowMinute: string): UnitPrice {
  const original = withTax(product.price)
  if (product.sale && isOnSale(product.sale, nowMinute)) {
    return { current: withTax(product.sale.price), original, onSale: true }
  }
  return { current: original, original, onSale: false }
}

export function shippingFor(subtotal: number): number {
  if (subtotal <= 0) return 0
  return subtotal >= FREE_SHIPPING_FROM ? 0 : SHIPPING_FEE
}

export function formatYen(n: number): string {
  return `${String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ',')} 円（税込）`
}
