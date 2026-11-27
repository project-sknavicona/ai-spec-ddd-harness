export type Sale = { price: number; from: string; to: string }

export type Product = {
  id: string
  name: string
  /** 税抜き */
  price: number
  stock: Record<string, number>
  sale?: Sale
  description: string
}

export type CartLine = { productId: string; size: string; qty: number }
