import type { Product } from '../../catalog/domain/product'
import { currentPrice, sizeAvailable } from '../../catalog/domain/product'
import { findProduct } from '../../catalog/domain/catalog'
import type { Money } from './money'

/** 同じ商品の同じサイズで、カートに入れられる数の上限。 */
export const MAX_PER_LINE = 5
/** 送料（税込）。 */
export const SHIPPING_FEE: Money = 550
/** 商品合計（税込）がこの額以上なら、送料は無料（ちょうども無料）。 */
export const FREE_SHIPPING_FROM: Money = 5500

export interface CartLine {
  productId: string
  size: string
  qty: number
}

/** カート：同じ商品・同じサイズは 1 行にまとめた、行の並び。 */
export type Cart = CartLine[]

export interface CartChange {
  cart: Cart
  error?: string
}

export interface SummaryLine {
  line: CartLine
  product: Product
  unitPrice: Money
  subtotal: Money
}

export interface CartSummary {
  lines: SummaryLine[]
  itemsTotal: Money
  shipping: Money
  total: Money
  empty: boolean
}

/** 1 以上の整数だけを数量として受け付ける（半角の数字。前後の空白は取り除く）。 */
export function parseQuantity(text: string): number | null {
  const t = text.trim()
  if (!/^[1-9]\d*$/.test(t)) return null
  const n = Number(t)
  return Number.isSafeInteger(n) ? n : null
}

const QUANTITY_ERROR = '数量は 1 以上の整数で入力してください。'

/** 同じ商品の同じサイズの数量を total にしてよいか。よければ null、だめなら知らせを返す。 */
function limitError(product: Product, size: string, current: number, total: number, showCurrent = true): string | null {
  const stock = product.stock[size] ?? 0
  const max = Math.min(stock, MAX_PER_LINE)
  if (total <= max) return null
  const already = showCurrent && current > 0 ? `（すでにカートに ${current} 点あります）` : ''
  if (stock <= MAX_PER_LINE) {
    return `「${product.name}」のサイズ ${size} は、在庫は ${stock} 点までです${already}。`
  }
  return `「${product.name}」のサイズ ${size} は、${MAX_PER_LINE} 点までです${already}。`
}

function indexOf(cart: Cart, productId: string, size: string): number {
  return cart.findIndex((l) => l.productId === productId && l.size === size)
}

/** カートに入れる。すでにある分と合わせて、在庫の数まで、かつ 5 点まで。 */
export function addToCart(cart: Cart, product: Product, size: string, qty: number): CartChange {
  if (!Number.isInteger(qty) || qty < 1) return { cart, error: QUANTITY_ERROR }
  if (!sizeAvailable(product, size)) {
    return { cart, error: `「${product.name}」のサイズ ${size} は売り切れです。` }
  }
  const i = indexOf(cart, product.id, size)
  const current = i >= 0 ? cart[i].qty : 0
  const error = limitError(product, size, current, current + qty)
  if (error) return { cart, error }
  const next = cart.map((l) => ({ ...l }))
  if (i >= 0) next[i].qty = current + qty
  else next.push({ productId: product.id, size, qty })
  return { cart: next }
}

/** カートの中で数量を変える。上限は、カートに入れるときと同じ。 */
export function setQuantity(cart: Cart, product: Product, size: string, qty: number): CartChange {
  if (!Number.isInteger(qty) || qty < 1) return { cart, error: QUANTITY_ERROR }
  const i = indexOf(cart, product.id, size)
  if (i < 0) return { cart }
  const error = limitError(product, size, 0, qty, false)
  if (error) return { cart, error }
  const next = cart.map((l) => ({ ...l }))
  next[i].qty = qty
  return { cart: next }
}

export function removeLine(cart: Cart, productId: string, size: string): Cart {
  return cart.filter((l) => !(l.productId === productId && l.size === size))
}

export function shippingFor(itemsTotal: Money): Money {
  if (itemsTotal <= 0) return 0
  return itemsTotal >= FREE_SHIPPING_FROM ? 0 : SHIPPING_FEE
}

/** カートを開いた時点（now）の単価（税込）で、金額を計算し直す。 */
export function summarize(cart: Cart, now: string): CartSummary {
  const lines: SummaryLine[] = []
  for (const line of cart) {
    const product = findProduct(line.productId)
    if (!product) continue
    const unitPrice = currentPrice(product, now).price
    lines.push({ line, product, unitPrice, subtotal: unitPrice * line.qty })
  }
  const itemsTotal = lines.reduce((sum, l) => sum + l.subtotal, 0)
  const shipping = shippingFor(itemsTotal)
  return { lines, itemsTotal, shipping, total: itemsTotal + shipping, empty: lines.length === 0 }
}
