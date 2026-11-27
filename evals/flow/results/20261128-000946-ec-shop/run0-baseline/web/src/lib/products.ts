import raw from '../../content/products.json'
import type { Product } from './types'

export const products: Product[] = raw as unknown as Product[]

export function findProduct(id: string): Product | undefined {
  return products.find((p) => p.id === id)
}

export function isSoldOut(p: Product): boolean {
  return Object.values(p.stock).every((n) => n <= 0)
}
