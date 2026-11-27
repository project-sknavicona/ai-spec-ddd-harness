import { priceIncludingTax, type Money } from './price'

export interface ProductRecord {
  id: string
  name: string
  price: number
  from?: string
  to?: string
}

interface MonthDay {
  month: number
  day: number
}

const key = ({ month, day }: MonthDay) => month * 100 + day
const parseMonthDay = (text: string): MonthDay => {
  const [month, day] = text.split('-').map(Number)
  return { month, day }
}

/** 集約 Product：品名・税抜価格・販売期間（月日、両端を含む）を持つ。 */
export class Product {
  constructor(private readonly record: ProductRecord) {
    if (Boolean(record.from) !== Boolean(record.to)) {
      throw new Error(`商品 ${record.id} の販売期間は、from と to の両方か、どちらも無いかのどちらかです`)
    }
  }

  get id(): string {
    return this.record.id
  }

  get name(): string {
    return this.record.name
  }

  get priceIncludingTax(): Money {
    return priceIncludingTax(this.record.price)
  }

  /** 販売期間の from の日から to の日まで（両端を含む）売る。from・to が無ければ通年。 */
  isOnSale(today: MonthDay): boolean {
    const { from, to } = this.record
    if (!from || !to) return true
    return key(parseMonthDay(from)) <= key(today) && key(today) <= key(parseMonthDay(to))
  }
}
