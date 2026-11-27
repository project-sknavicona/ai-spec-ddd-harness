import type { Product } from './types'

export const MAX_PER_SIZE = 5

/** そのサイズで、カートに入れられる合計の上限。 */
export function limitFor(product: Product, size: string): number {
  return Math.min(Math.max(product.stock[size] ?? 0, 0), MAX_PER_SIZE)
}

export type QtyResult = { ok: true; qty: number } | { ok: false; error: string }

export function parseQty(raw: unknown): QtyResult {
  if (raw === '' || raw === null || raw === undefined || (typeof raw === 'number' && Number.isNaN(raw))) {
    return { ok: false, error: '数量を入力してください。' }
  }
  const n = typeof raw === 'number' ? raw : Number(String(raw).trim())
  if (!Number.isInteger(n) || n < 1) {
    return { ok: false, error: '数量は 1 以上の整数で入力してください。' }
  }
  return { ok: true, qty: n }
}

/** カートに足してよいか。だめなら、理由（日本語）を返す。 */
export function checkAdd(product: Product, size: string, qty: number, inCart: number): string | null {
  const limit = limitFor(product, size)
  if (limit <= 0) return `「${size}」は売り切れです。`
  if (inCart + qty <= limit) return null
  const why =
    (product.stock[size] ?? 0) < MAX_PER_SIZE
      ? `「${size}」の在庫は ${limit} 点です`
      : `同じ商品の同じサイズは ${MAX_PER_SIZE} 点までです`
  const rest = limit - inCart
  if (inCart > 0) {
    return rest > 0
      ? `${why}。カートに ${inCart} 点入っているので、あと ${rest} 点まで入れられます。`
      : `${why}。すでにカートに ${inCart} 点入っているので、これ以上は入れられません。`
  }
  return `${why}。${limit} 点以内で入力してください。`
}
