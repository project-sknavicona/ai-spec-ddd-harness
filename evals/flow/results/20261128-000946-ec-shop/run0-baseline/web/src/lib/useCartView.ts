import { computed } from 'vue'
import { cart } from './cart'
import { findProduct } from './products'
import { shippingFor, unitPrice } from './pricing'
import { useNow } from './useNow'

/** カートの行に、名前と値段をつけたもの。 */
export function useCartView() {
  const now = useNow()
  const rows = computed(() =>
    cart.lines.value.flatMap((line) => {
      const product = findProduct(line.productId)
      if (!product) return []
      const price = unitPrice(product, now.value)
      return [{ line, product, price, subtotal: price.current * line.qty }]
    }),
  )
  const subtotal = computed(() => rows.value.reduce((n, r) => n + r.subtotal, 0))
  const shipping = computed(() => shippingFor(subtotal.value))
  const total = computed(() => subtotal.value + shipping.value)
  return { rows, subtotal, shipping, total }
}
