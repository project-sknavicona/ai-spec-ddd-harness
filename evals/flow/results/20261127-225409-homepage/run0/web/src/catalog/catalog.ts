// 日本時間の日時（YYYY-MM-DDTHH:mm）
export type Instant = string

export type ProductData = { id: string; name: string; price: number; from?: string; to?: string }

// 税抜き価格（円）
export type PriceExcludingTax = number

// 税込み価格（円）：税抜き価格を 1.08 倍し、1 円未満を切り捨てる（整数で計算する）
export type TaxIncludedPrice = number

export function taxIncluded(price: PriceExcludingTax): TaxIncludedPrice {
  return Math.floor((price * 108) / 100)
}

// 「302 円（税込）」「1,620 円（税込）」の書き方
export function formatTaxIncluded(price: PriceExcludingTax): string {
  return `${taxIncluded(price).toLocaleString('en-US')} 円（税込）`
}

// 販売期間：月日（MM-DD）。from・to の両方の日を含み、毎年くり返す
export class SalesPeriod {
  constructor(private readonly from: string, private readonly to: string) {}

  contains(instant: Instant): boolean {
    const md = instant.slice(5, 10)
    return md >= this.from && md <= this.to
  }
}

export class Product {
  readonly period: SalesPeriod | null
  constructor(readonly data: ProductData) {
    this.period = data.from && data.to ? new SalesPeriod(data.from, data.to) : null
  }
  get name(): string {
    return this.data.name
  }
  get price(): PriceExcludingTax {
    return this.data.price
  }
  // 販売期間の無い商品は通年で売っている
  onSale(instant: Instant): boolean {
    return this.period === null || this.period.contains(instant)
  }
}

export class Catalog {
  private readonly products: Product[]
  constructor(data: ProductData[]) {
    this.products = data.map((d) => new Product(d))
  }
  // その日に売っている商品を、もとの並びのまま返す
  onSale(instant: Instant): Product[] {
    return this.products.filter((p) => p.onSale(instant))
  }
}
