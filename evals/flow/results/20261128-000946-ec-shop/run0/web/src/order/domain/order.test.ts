import { describe, it, expect } from 'vitest'
import { placeOrder, validateCustomer, type CustomerInput } from './order'
import { addToCart, type Cart } from '../../cart/domain/cart'
import { findProduct } from '../../catalog/domain/catalog'

const good: CustomerInput = {
  name: '山田 太郎',
  postal: '150-0001',
  address: '東京都渋谷区神宮前 1-1-1',
  email: 'taro@example.com',
}

function cartOf(id: string, size: string, qty: number): Cart {
  return addToCart([], findProduct(id)!, size, qty).cart
}

const NOW = '2026-11-27T12:00'
const errorsOf = (input: CustomerInput) => {
  const r = validateCustomer(input)
  return r.ok ? [] : Object.values(r.errors)
}

describe('FEAT-0003 注文（業務の決まり）', () => {
  it('AC-0003-01 4 つの入力のどれかが空だと、その項目の名前と「入力してください」を含む知らせが出る', () => {
    const labels = { name: '氏名', postal: '郵便番号', address: '住所', email: 'メールアドレス' } as const
    for (const key of Object.keys(labels) as Array<keyof typeof labels>) {
      const r = validateCustomer({ ...good, [key]: '' })
      expect(r.ok).toBe(false)
      if (!r.ok) {
        expect(r.errors[key]).toContain(labels[key])
        expect(r.errors[key]).toContain('入力してください')
      }
    }
  })

  it('AC-0003-01 空白だけの入力も、空として扱う', () => {
    const r = validateCustomer({ ...good, name: '   　 ' })
    expect(r.ok).toBe(false)
    if (!r.ok) expect(r.errors.name).toContain('入力してください')
  })

  it('AC-0003-02 郵便番号は 7 桁の半角の数字（3 桁目と 4 桁目の間のハイフンは自由）', () => {
    const ok = (postal: string) => validateCustomer({ ...good, postal }).ok
    expect(ok('1500001')).toBe(true)
    expect(ok('150-0001')).toBe(true)
    for (const bad of ['150001', '１５０−０００１', '150-00011', '15-00001']) {
      expect(ok(bad)).toBe(false)
      expect(errorsOf({ ...good, postal: bad }).join('')).toContain('7 桁の半角の数字')
    }
    const r = validateCustomer({ ...good, postal: '150-0001' })
    expect(r.ok).toBe(true)
    if (r.ok) expect(r.customer.postal).toBe('1500001')
  })

  it('AC-0003-03 メールは、@ がちょうど 1 つで両側に文字があり、空白を含まない', () => {
    const ok = (email: string) => validateCustomer({ ...good, email }).ok
    expect(ok('a@b')).toBe(true)
    expect(ok(' a@b ')).toBe(true)
    for (const bad of ['@b', 'a@', 'a b@c', 'a@@b']) {
      expect(ok(bad)).toBe(false)
      expect(errorsOf({ ...good, email: bad }).join('')).toContain('メールアドレスの形')
    }
  })

  it('AC-0003-04 氏名は 50 字まで、住所は 200 字まで', () => {
    const ok = (name: string, address: string) => validateCustomer({ ...good, name, address }).ok
    expect(ok('あ'.repeat(50), 'い'.repeat(200))).toBe(true)
    expect(ok('あ'.repeat(51), 'い'.repeat(200))).toBe(false)
    expect(ok('あ'.repeat(50), 'い'.repeat(201))).toBe(false)
    expect(errorsOf({ ...good, name: 'あ'.repeat(51) }).join('')).toContain('50 字まで')
    expect(errorsOf({ ...good, address: 'い'.repeat(201) }).join('')).toContain('200 字まで')
  })

  it('AC-0003-04 文字数は、見た目の 1 文字（絵文字や結合文字は 1 文字）で数える', () => {
    const family = '👨‍👩‍👧' // 複数のコードポイントで 1 文字
    expect(validateCustomer({ ...good, name: family.repeat(50) }).ok).toBe(true)
    expect(validateCustomer({ ...good, name: family.repeat(51) }).ok).toBe(false)
  })

  it('AC-0003-05 受け付けると、カートのお支払い合計（送料込み）が出て、カートは空になる', () => {
    const r = placeOrder(good, cartOf('socks-3p', 'FREE', 1), NOW)
    expect(r.ok).toBe(true)
    if (r.ok) {
      expect(r.order.total).toBe(1870)
      expect(r.order.status).toBe('accepted')
      expect(r.remainingCart).toEqual([])
    }
    // 商品データの在庫は、受け付けても変わらない
    expect(findProduct('socks-3p')!.stock.FREE).toBe(20)
  })

  it('AC-0003-06 カートが空なら、入力が正しくても受け付けない', () => {
    const r = placeOrder(good, [], NOW)
    expect(r.ok).toBe(false)
    if (!r.ok) expect(r.errors.join('')).toContain('カートに商品がありません')
  })

  it('AC-0003-07 カートで見せていた額で受け付ける（セールが終わっていても）', () => {
    const cart = cartOf('wool-cap', 'FREE', 1)
    const r = placeOrder(good, cart, '2026-12-16T00:00', 2530)
    expect(r.ok).toBe(true)
    if (r.ok) expect(r.order.total).toBe(2530)
    // カートを開いていなければ、受け付けるときの日時で計算する
    const fresh = placeOrder(good, cart, '2026-12-16T00:00')
    expect(fresh.ok).toBe(true)
    if (fresh.ok) expect(fresh.order.total).toBe(2579 + 550)
  })
})
