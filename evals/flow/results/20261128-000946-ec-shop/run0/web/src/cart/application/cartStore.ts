import { reactive } from 'vue'
import { addToCart, removeLine, setQuantity, type CartChange, type CartLine } from '../domain/cart'
import type { Product } from '../../catalog/domain/product'

const KEY = 'orbit-supply-cart'

function load(): CartLine[] {
  try {
    const raw = sessionStorage.getItem(KEY)
    const parsed = raw ? JSON.parse(raw) : []
    return Array.isArray(parsed) ? parsed : []
  } catch {
    return []
  }
}

/** quotedTotal：カートの画面で見せているお支払い合計。注文は、この額で受け付ける。 */
export const cartState = reactive<{ lines: CartLine[]; quotedTotal: number | null }>({ lines: load(), quotedTotal: null })

function commit(next: CartLine[]) {
  cartState.lines = next
  cartState.quotedTotal = null
  try {
    sessionStorage.setItem(KEY, JSON.stringify(next))
  } catch {
    // 保存できなくても、画面の間は持ち続ける。
  }
}

function apply(change: CartChange): string | undefined {
  if (!change.error) commit(change.cart)
  return change.error
}

export function addItem(product: Product, size: string, qty: number): string | undefined {
  return apply(addToCart(cartState.lines, product, size, qty))
}

export function changeQuantity(product: Product, size: string, qty: number): string | undefined {
  return apply(setQuantity(cartState.lines, product, size, qty))
}

export function removeItem(productId: string, size: string) {
  commit(removeLine(cartState.lines, productId, size))
}

export function clearCart() {
  commit([])
}

/** カートの画面で見せたお支払い合計を覚える。 */
export function quoteTotal(total: number | null) {
  cartState.quotedTotal = total
}
