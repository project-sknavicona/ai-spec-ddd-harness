import { describe, it, expect } from 'vitest'
import { taxIncluded, formatPrice, visibleProducts, type Product } from './products'
import { parseJst } from './jst'
import raw from '../../../content/products.json'

const at = (s: string) => parseJst(s)!
const products = raw as Product[]

describe('AC-0001-11 税込み価格（8%、1 円未満は切り捨て）', () => {
  it.each([
    [150, '162 円（税込）'],
    [155, '167 円（税込）'],
    [280, '302 円（税込）'],
    [999, '1,078 円（税込）'],
  ])('税抜き %i 円 → %s', (net, text) => {
    expect(formatPrice(taxIncluded(net))).toBe(text)
  })
})

describe('AC-0001-08 products.json の税込み価格', () => {
  it('5 件の価格', () => {
    const names = visibleProducts(products, at('2026-12-14T10:00')).map((p) => [p.name, formatPrice(taxIncluded(p.price))])
    expect(names).toEqual([
      ['角食パン', '302 円（税込）'],
      ['クロワッサン', '248 円（税込）'],
      ['こしあんぱん', '210 円（税込）'],
      ['メロンパン', '378 円（税込）'],
      ['シュトーレン', '1,620 円（税込）'],
    ])
  })
})

describe('AC-0001-09 季節商品の売る期間（両端を含む）', () => {
  const stollen = (now: string) =>
    visibleProducts(products, at(now)).some((p) => p.id === 'stollen')
  it.each([
    ['2026-11-30T10:00', false],
    ['2026-12-01T10:00', true],
    ['2026-12-25T10:00', true],
    ['2026-12-26T10:00', false],
    ['2027-12-10T10:00', true],
  ])('%s → 出る=%s', (now, shown) => {
    expect(stollen(now)).toBe(shown)
  })
  it('そのほかの 4 つは、いつでも出る', () => {
    expect(visibleProducts(products, at('2026-11-30T10:00'))).toHaveLength(4)
  })
})

describe('AC-0001-14 年をまたぐ期間は、その商品だけ出さない', () => {
  it('from が to より後', () => {
    const list: Product[] = [
      { id: 'a', name: 'A', price: 100 },
      { id: 'w', name: 'W', price: 100, from: '12-20', to: '01-10' },
    ]
    expect(visibleProducts(list, at('2026-12-25T10:00')).map((p) => p.id)).toEqual(['a'])
  })
})
