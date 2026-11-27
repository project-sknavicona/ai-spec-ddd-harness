import { describe, it, expect } from 'vitest'
import {
  addToCart,
  parseQuantity,
  removeLine,
  setQuantity,
  shippingFor,
  summarize,
  type CartLine,
} from './cart'
import { findProduct } from '../../catalog/domain/catalog'

const p = (id: string) => findProduct(id)!
const NOW = '2026-11-27T12:00'

function addAll(entries: Array<[string, string, number]>, cart: CartLine[] = []): CartLine[] {
  return entries.reduce((c, [id, size, qty]) => {
    const r = addToCart(c, p(id), size, qty)
    if (r.error) throw new Error(r.error)
    return r.cart
  }, cart)
}

describe('FEAT-0002 カート（業務の決まり）', () => {
  it('AC-0002-01 在庫 1 のサイズは、1 点入れたあと、もう 1 点は入らない', () => {
    const first = addToCart([], p('wide-denim'), '32', 1)
    expect(first.error).toBeUndefined()
    const second = addToCart(first.cart, p('wide-denim'), '32', 1)
    expect(second.error).toContain('在庫は 1 点まで')
    expect(second.cart).toEqual(first.cart)
    expect(second.cart[0].qty).toBe(1)
  })

  it('AC-0002-02 すでにカートにある分も合わせて、5 点までしか入れられない', () => {
    const cart = addAll([['socks-3p', 'FREE', 3]])
    const r = addToCart(cart, p('socks-3p'), 'FREE', 3)
    expect(r.error).toContain('5 点まで')
    expect(r.cart[0].qty).toBe(3)
  })

  it('AC-0002-03 5 点までは入り、6 点目と、数量 6 は入らない', () => {
    const five = addToCart([], p('socks-3p'), 'FREE', 5)
    expect(five.error).toBeUndefined()
    expect(addToCart(five.cart, p('socks-3p'), 'FREE', 1).error).toContain('5 点まで')
    expect(addToCart([], p('socks-3p'), 'FREE', 6).error).toContain('5 点まで')
  })

  it('AC-0002-04 0・小数・空の数量は、カートに入らず、カートも変わらない', () => {
    const cart = addAll([['socks-3p', 'FREE', 1]])
    for (const qty of [0, 1.5, Number.NaN, -1]) {
      const added = addToCart(cart, p('socks-3p'), 'FREE', qty)
      expect(added.error).toContain('1 以上の整数')
      expect(added.cart).toEqual(cart)
      const changed = setQuantity(cart, p('socks-3p'), 'FREE', qty)
      expect(changed.error).toContain('1 以上の整数')
      expect(changed.cart).toEqual(cart)
    }
  })

  it('AC-0002-04 数量が 1 以上の整数でないときは、入らない', () => {
    for (const bad of ['0', '1.5', '', '  ', '-1', 'あ', '１']) {
      expect(parseQuantity(bad)).toBeNull()
    }
    expect(parseQuantity('3')).toBe(3)
    expect(parseQuantity(' 2 ')).toBe(2)
  })

  it('AC-0002-05 小計は単価（税込）× 数量、商品合計・送料・お支払い合計', () => {
    const cart = addAll([['oversize-shirt', 'S', 2]])
    const s = summarize(cart, NOW)
    expect(s.lines[0].unitPrice).toBe(8580)
    expect(s.lines[0].subtotal).toBe(17160)
    expect(s.itemsTotal).toBe(17160)
    expect(s.shipping).toBe(0)
    expect(s.total).toBe(17160)
  })

  it('AC-0002-06 商品合計が 5,500 円に届かないと、送料は 550 円', () => {
    const s = summarize(addAll([['socks-3p', 'FREE', 1]]), NOW)
    expect(s.itemsTotal).toBe(1320)
    expect(s.shipping).toBe(550)
    expect(s.total).toBe(1870)
  })

  it('AC-0002-07 5,500 円ちょうどは、送料が無料', () => {
    const s = summarize(addAll([['canvas-tote', 'FREE', 1]]), NOW)
    expect(s.itemsTotal).toBe(5500)
    expect(s.shipping).toBe(0)
    expect(s.total).toBe(5500)
    expect(shippingFor(5499)).toBe(550)
    expect(shippingFor(5500)).toBe(0)
  })

  it('AC-0002-08 5,280 円は送料 550 円で、お支払い合計は 5,830 円', () => {
    const s = summarize(addAll([['socks-3p', 'FREE', 4]]), NOW)
    expect(s.itemsTotal).toBe(5280)
    expect(s.shipping).toBe(550)
    expect(s.total).toBe(5830)
  })

  it('AC-0002-09 空のカートは、送料 0 円・お支払い合計 0 円で、注文へは進めない', () => {
    const s = summarize([], NOW)
    expect(s.empty).toBe(true)
    expect(s.shipping).toBe(0)
    expect(s.total).toBe(0)
  })

  it('AC-0002-10 カートを開いた時点の単価で計算し直す（セールの開始）', () => {
    const cart = addAll([['wool-cap', 'FREE', 1]])
    expect(summarize(cart, '2026-12-09T12:00').lines[0].unitPrice).toBe(2579)
    const after = summarize(cart, '2026-12-10T12:00')
    expect(after.lines[0].unitPrice).toBe(1980)
    expect(after.shipping).toBe(550)
    expect(after.total).toBe(2530)
  })

  it('AC-0002-11 数量を変えるときも、同じ上限を守る', () => {
    const cart = addAll([['socks-3p', 'FREE', 5]])
    const over = setQuantity(cart, p('socks-3p'), 'FREE', 6)
    expect(over.error).toContain('5 点まで')
    expect(over.cart[0].qty).toBe(5)
    const ok = setQuantity(cart, p('socks-3p'), 'FREE', 2)
    expect(ok.error).toBeUndefined()
    expect(summarize(ok.cart, NOW).lines[0].subtotal).toBe(2640)
  })

  it('AC-0002-12 行を削除すると、その行だけがカートから除かれる', () => {
    const cart = addAll([
      ['socks-3p', 'FREE', 1],
      ['canvas-tote', 'FREE', 1],
    ])
    const after = removeLine(cart, 'socks-3p', 'FREE')
    expect(after).toHaveLength(1)
    expect(after[0].productId).toBe('canvas-tote')
    expect(summarize(after, NOW).itemsTotal).toBe(5500)
  })

  it('AC-0002-13 商品合計は小計の合計', () => {
    const s = summarize(
      addAll([
        ['socks-3p', 'FREE', 2],
        ['canvas-tote', 'FREE', 1],
      ]),
      NOW,
    )
    expect(s.lines.map((l) => l.subtotal)).toEqual([2640, 5500])
    expect(s.itemsTotal).toBe(8140)
    expect(s.shipping).toBe(0)
    expect(s.total).toBe(8140)
  })

  it('AC-0002-14 セール開始で、送料の判定もセールの値段（税込）の小計で行う', () => {
    const cart = addAll([
      ['wool-cap', 'FREE', 2],
      ['socks-3p', 'FREE', 1],
    ])
    const before = summarize(cart, '2026-12-09T12:00')
    expect(before.itemsTotal).toBe(2579 * 2 + 1320)
    expect(before.shipping).toBe(0) // セール前は 6,478 円で送料無料。セールで 5,280 円になり、送料が付く
    const s = summarize(cart, '2026-12-10T12:00')
    expect(s.lines[0].subtotal).toBe(3960)
    expect(s.itemsTotal).toBe(5280)
    expect(s.shipping).toBe(550)
    expect(s.total).toBe(5830)
  })

  it('同じ商品の同じサイズは 1 行にまとめる（FEAT-0002 の詳細）', () => {
    const cart = addAll([
      ['socks-3p', 'FREE', 1],
      ['socks-3p', 'FREE', 2],
    ])
    expect(cart).toEqual([{ productId: 'socks-3p', size: 'FREE', qty: 3 }])
  })
})
