import { describe, it, expect } from 'vitest'
import { priceIncludingTax, formatPrice } from '../../src/catalog/price'

describe('FEAT-0003 税込み価格の計算', () => {
  it('AC-0003-02 8 % をかけて 1 円未満を切り捨てる（整数で計算する）', () => {
    expect(priceIncludingTax(280)).toBe(302)
    expect(priceIncludingTax(195)).toBe(210)
    expect(priceIncludingTax(99)).toBe(106)
    expect(priceIncludingTax(100)).toBe(108)
  })
  it('AC-0003-04 3 桁ごとにコンマを付ける', () => {
    expect(formatPrice(1620)).toBe('1,620 円（税込）')
    expect(formatPrice(302)).toBe('302 円（税込）')
  })
})
