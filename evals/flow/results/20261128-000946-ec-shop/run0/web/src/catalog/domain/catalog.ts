import data from '../../../content/products.json'
import type { Product } from './product'

const products = data as unknown as Product[]

export function listProducts(): Product[] {
  return products
}

export function findProduct(id: string): Product | undefined {
  return products.find((p) => p.id === id)
}
