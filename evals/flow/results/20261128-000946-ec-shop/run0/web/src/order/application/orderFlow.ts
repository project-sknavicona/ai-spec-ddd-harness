import { cartState, clearCart } from '../../cart/application/cartStore'
import { placeOrder, type CustomerInput, type Order } from '../domain/order'

export interface SubmitResult {
  ok: boolean
  errors: string[]
  order?: Order
}

/** 注文を受け付ける。受け付けたら、カートを空にする。 */
export function submitOrder(input: CustomerInput, now: string): SubmitResult {
  const result = placeOrder(input, cartState.lines, now, cartState.quotedTotal)
  if (!result.ok) return { ok: false, errors: result.errors }
  clearCart()
  return { ok: true, errors: [], order: result.order }
}
