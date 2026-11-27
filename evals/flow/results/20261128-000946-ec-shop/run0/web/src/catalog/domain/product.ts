import { isOnSale, type Sale } from './sale'
import { taxIncluded, type Money } from './money'

export interface Product {
  id: string
  name: string
  price: number // 税抜き
  stock: Record<string, number>
  sale?: Sale
  description: string
}

export interface CurrentPrice {
  price: Money // 税込みの 1 点の値段（今の値段）
  originalPrice?: Money // セール中だけ。元の税込みの値段
  onSale: boolean
}

/** 今の日時で決まる、税込みの 1 点の値段。 */
export function currentPrice(product: Product, now: string): CurrentPrice {
  if (product.sale && isOnSale(product.sale, now)) {
    return {
      price: taxIncluded(product.sale.price),
      originalPrice: taxIncluded(product.price),
      onSale: true,
    }
  }
  return { price: taxIncluded(product.price), onSale: false }
}

export function sizes(product: Product): string[] {
  return Object.keys(product.stock)
}

export function sizeAvailable(product: Product, size: string): boolean {
  return (product.stock[size] ?? 0) > 0
}

export function isSoldOut(product: Product): boolean {
  return sizes(product).every((s) => !sizeAvailable(product, s))
}
