import { describe, expect, it } from 'vitest'
import { formatPrice, isOnSale, priceWithTax } from './products'

const d = (month: number, day: number) => ({ year: 2026, month, day })

describe('税込み価格', () => {
  it('8% で 1 円未満切り捨て', () => {
    expect(priceWithTax(280)).toBe(302)
    expect(priceWithTax(230)).toBe(248)
    expect(priceWithTax(195)).toBe(210)
    expect(priceWithTax(350)).toBe(378)
    expect(priceWithTax(1500)).toBe(1620)
  })
  it('3 桁ごとにコンマ', () => {
    expect(formatPrice(280)).toBe('302円（税込）')
    expect(formatPrice(1500)).toBe('1,620円（税込）')
  })
})

describe('販売期間', () => {
  const stollen = { from: '12-01', to: '12-25' }
  it('両端の日を含む', () => {
    expect(isOnSale(stollen, d(12, 1))).toBe(true)
    expect(isOnSale(stollen, d(12, 25))).toBe(true)
  })
  it('期間の外は売らない', () => {
    expect(isOnSale(stollen, d(11, 30))).toBe(false)
    expect(isOnSale(stollen, d(12, 26))).toBe(false)
  })
  it('期間なしは通年', () => {
    expect(isOnSale({}, d(7, 1))).toBe(true)
  })
  it('年をまたぐ期間', () => {
    const p = { from: '12-20', to: '01-05' }
    expect(isOnSale(p, d(12, 31))).toBe(true)
    expect(isOnSale(p, d(1, 5))).toBe(true)
    expect(isOnSale(p, d(1, 6))).toBe(false)
    expect(isOnSale(p, d(12, 19))).toBe(false)
  })
})
