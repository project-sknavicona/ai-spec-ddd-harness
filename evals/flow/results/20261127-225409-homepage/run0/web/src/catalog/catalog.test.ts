import { describe, expect, it } from 'vitest'
import { Catalog, formatTaxIncluded, SalesPeriod, taxIncluded } from './catalog'

describe('商品の決まり（INV-0003・INV-0004）', () => {
  it('税込み価格は 1.08 倍して 1 円未満を切り捨てる', () => {
    expect([100, 199, 1, 280, 195, 350, 1500].map(taxIncluded)).toEqual([108, 214, 1, 302, 210, 378, 1620])
  })
  it('価格は数字と円の間を空け、3 桁ごとにコンマを付ける', () => {
    expect(formatTaxIncluded(1500)).toBe('1,620 円（税込）')
    expect(formatTaxIncluded(195)).toBe('210 円（税込）')
  })
  it('販売期間は両方の日を含み、毎年くり返す', () => {
    const p = new SalesPeriod('12-01', '12-25')
    expect([p.contains('2026-12-01'), p.contains('2026-12-25'), p.contains('2026-11-30'), p.contains('2030-12-26')]).toEqual([true, true, false, false])
  })
  it('販売期間の無い商品は通年で売っている', () => {
    const c = new Catalog([{ id: 'a', name: 'A', price: 100 }])
    expect(c.onSale('2026-07-01T10:00').map((p) => p.name)).toEqual(['A'])
  })
})
