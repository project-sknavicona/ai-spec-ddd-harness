import type { Jst } from './jst'

export interface Product {
  id: string
  name: string
  price: number // 税抜き（整数の円）
  from?: string // 売る期間の始め（MM-DD）
  to?: string // 売る期間の終わり（MM-DD、その日を含む）
}

// 税込み価格（円、整数）。税率 8%、1 円未満は切り捨て
export interface TaxIncludedPrice {
  readonly yen: number
}

// 整数で計算し、小数の誤差を避ける
export function taxIncluded(net: number): TaxIncludedPrice {
  return { yen: Math.floor((net * 108) / 100) }
}

export function formatPrice(gross: TaxIncludedPrice): string {
  return `${gross.yen.toLocaleString('en-US')} 円（税込）`
}

export function visibleProducts(products: readonly Product[], now: Jst): Product[] {
  const md = now.date.slice(5)
  return products.filter((p) => {
    if (!p.from && !p.to) return true
    if (!p.from || !p.to) return false // 片方だけの期間は扱わない
    if (p.from > p.to) return false // 年をまたぐ期間は扱わない
    return md >= p.from && md <= p.to
  })
}
