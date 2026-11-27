import { describe, expect, it } from 'vitest'
import { formatYen, shippingFor, unitPrice, withTax } from '../lib/pricing'
import { isOnSale, parseNow } from '../lib/time'
import { checkAdd, parseQty } from '../lib/rules'
import { normalizePostal, validateOrder } from '../lib/order'
import { findProduct } from '../lib/products'

const cap = findProduct('wool-cap')!
const shirt = findProduct('oversize-shirt')!

describe('価格', () => {
  it('税込は 1 円未満切り捨て', () => {
    expect(withTax(7800)).toBe(8580)
    expect(withTax(12000)).toBe(13200)
    expect(withTax(1800)).toBe(1980)
    expect(withTax(2345)).toBe(2579)
  })
  it('コンマ区切り', () => {
    expect(formatYen(8580)).toBe('8,580 円（税込）')
    expect(formatYen(550)).toBe('550 円（税込）')
    expect(formatYen(1234567)).toBe('1,234,567 円（税込）')
  })
  it('送料は 5,500 円ちょうどで無料', () => {
    expect(shippingFor(5499)).toBe(550)
    expect(shippingFor(5500)).toBe(0)
    expect(shippingFor(0)).toBe(0)
  })
})

describe('セール期間（日本時間・分の終わりまで）', () => {
  it('境界', () => {
    expect(unitPrice(cap, '2026-12-09T23:59').onSale).toBe(false)
    expect(unitPrice(cap, '2026-12-10T00:00').current).toBe(1980)
    expect(unitPrice(cap, '2026-12-15T23:59').onSale).toBe(true)
    expect(unitPrice(cap, '2026-12-16T00:00').current).toBe(2579)
    expect(isOnSale(undefined, '2026-12-10T00:00')).toBe(false)
  })
})

describe('now', () => {
  it('解釈', () => {
    expect(parseNow('2026-12-10T12:00')).toBe('2026-12-10T12:00')
    expect(parseNow('2026-12-15T23:59:59')).toBe('2026-12-15T23:59')
    expect(parseNow('2026-13-10T12:00')).toBeNull()
    expect(parseNow('2026-12-10T24:00')).toBeNull()
    expect(parseNow('abc')).toBeNull()
  })
})

describe('数量', () => {
  it('入力の誤り', () => {
    for (const bad of ['', 0, -1, 1.5, 'abc', NaN]) expect(parseQty(bad).ok).toBe(false)
    expect(parseQty('3')).toEqual({ ok: true, qty: 3 })
  })
  it('在庫と 5 点の上限（カートの分も数える）', () => {
    expect(checkAdd(shirt, 'S', 3, 0)).toBeNull()
    expect(checkAdd(shirt, 'S', 1, 3)).toMatch(/在庫/)
    expect(checkAdd(shirt, 'L', 5, 0)).toBeNull()
    expect(checkAdd(shirt, 'L', 3, 3)).toMatch(/5 点/)
    expect(checkAdd(shirt, 'M', 1, 0)).toMatch(/売り切れ/)
  })
})

describe('注文の入力', () => {
  const ok = { name: '山田 太郎', postal: '123-4567', address: '東京都', email: 'a@example.com' }
  it('正しい入力', () => {
    expect(validateOrder(ok)).toEqual([])
    expect(validateOrder({ ...ok, postal: '1234567' })).toEqual([])
    expect(validateOrder({ ...ok, postal: '１２３－４５６７' })).toEqual([])
  })
  it('誤り', () => {
    expect(validateOrder({ name: ' ', postal: '', address: '', email: '' })).toHaveLength(4)
    expect(normalizePostal('12-34567')).toBeNull()
    expect(validateOrder({ ...ok, postal: '123-456' })[0]).toMatch(/郵便番号/)
    expect(validateOrder({ ...ok, email: 'a@b' })[0]).toMatch(/メール/)
  })
})
