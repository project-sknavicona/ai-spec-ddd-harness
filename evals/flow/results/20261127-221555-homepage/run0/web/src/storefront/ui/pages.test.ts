import { describe, it, expect } from 'vitest'
import { mount } from '@vue/test-utils'
import { parseJst } from '../domain/jst'
import HomePage from './HomePage.vue'
import ProductsPage from './ProductsPage.vue'
import ShopPage from './ShopPage.vue'
import type { Product } from '../domain/products'

const at = (s: string) => parseJst(s)!
const text = (w: ReturnType<typeof mount>, id: string) => w.get(`[data-testid="${id}"]`).text()

const mounted = (now: string, calendar?: { closedExtra: string[] }) =>
  mount(HomePage, { props: { now: at(now), ...(calendar ? { calendar } : {}) } })

describe('トップの店の状態', () => {
  it('AC-0001-01 営業中を出し、main の先頭に置く', () => {
    const w = mounted('2026-12-14T10:00')
    expect(text(w, 'open-status')).toBe('営業中')
    const first = w.get('main').element.firstElementChild!
    expect(first.querySelector('[data-testid="open-status"]')).not.toBeNull()
  })

  it('AC-0001-02 営業日の 7:59・8:00・17:59・18:00 の表示', () => {
    const shown = ['07:59', '08:00', '17:59', '18:00'].map((t) => text(mounted(`2026-12-14T${t}`), 'open-status'))
    expect(shown).toEqual(['営業時間外', '営業中', '営業中', '営業時間外'])
  })

  it('AC-0001-03 火曜・第 3 水曜・年末年始は本日休業と表示', () => {
    const days = ['2026-12-15', '2026-12-16', '2027-12-15', '2026-12-31', '2027-01-03']
    expect(days.map((d) => text(mounted(`${d}T10:00`), 'open-status'))).toEqual(days.map(() => '本日休業'))
  })

  it('AC-0001-04 第 2・第 4 水曜・1/4・祝日の月曜は営業中と表示', () => {
    const days = ['2026-12-09', '2026-12-23', '2027-01-04', '2026-11-23']
    expect(days.map((d) => text(mounted(`${d}T10:00`), 'open-status'))).toEqual(days.map(() => '営業中'))
  })
})

describe('AC-0001-05〜07 次に営業する日時の表示', () => {
  it.each([
    ['2026-12-14T18:00', '営業時間外', '12月17日（木）8:00', '2026-12-17T08:00'],
    ['2026-12-14T07:00', '営業時間外', '12月14日（月）8:00', '2026-12-14T08:00'],
    ['2026-12-15T10:00', '本日休業', '12月17日（木）8:00', '2026-12-17T08:00'],
  ])('%s', (now, status, label, iso) => {
    const w = mounted(now)
    expect(text(w, 'open-status')).toBe(status)
    expect(text(w, 'open-next')).toBe(label)
    expect(w.get('[data-testid="open-next"]').attributes('data-datetime')).toBe(iso)
  })
  it('営業中は次の営業を出さない', () => {
    expect(mounted('2026-12-14T10:00').find('[data-testid="open-next"]').exists()).toBe(false)
  })
})

describe('商品の画面', () => {
  const list = (now: string, products?: Product[]) =>
    mount(ProductsPage, { props: { now: at(now), ...(products ? { products } : {}) } })
  const names = (w: ReturnType<typeof mount>) => w.findAll('[data-testid="product-name"]').map((e) => e.text())

  it('AC-0001-08 5 つの商品の名前と価格', () => {
    const w = list('2026-12-14T10:00')
    expect(w.findAll('[data-testid="product-item"]')).toHaveLength(5)
    expect(names(w)).toEqual(['角食パン', 'クロワッサン', 'こしあんぱん', 'メロンパン', 'シュトーレン'])
    expect(w.findAll('[data-testid="product-price"]').map((e) => e.text())).toEqual([
      '302 円（税込）', '248 円（税込）', '210 円（税込）', '378 円（税込）', '1,620 円（税込）',
    ])
  })

  it('AC-0001-09 シュトーレンの売る期間（11-30・12-01・12-25・12-26・翌年 12-10）', () => {
    const counts = ['2026-11-30', '2026-12-01', '2026-12-25', '2026-12-26', '2027-12-10'].map((d) => {
      const w = list(`${d}T10:00`)
      return [names(w).length, names(w).includes('シュトーレン')]
    })
    expect(counts).toEqual([[4, false], [5, true], [5, true], [4, false], [5, true]])
  })

  it('AC-0001-10 商品が無いとき', () => {
    const w = list('2026-12-14T10:00', [])
    expect(w.findAll('[data-testid="product-item"]')).toHaveLength(0)
    expect(w.text()).toContain('ただいま、ご案内できる商品はありません')
  })

  it('AC-0001-11 税込み価格（150・155・280・999 円）', () => {
    const products = [150, 155, 280, 999].map((price) => ({ id: `p${price}`, name: `P${price}`, price }))
    expect(list('2026-12-14T10:00', products).findAll('[data-testid="product-price"]').map((e) => e.text())).toEqual([
      '162 円（税込）', '167 円（税込）', '302 円（税込）', '1,078 円（税込）',
    ])
  })

  it('AC-0001-14 年をまたぐ期間の商品だけ出さず、画面は壊れない', () => {
    const products: Product[] = [
      { id: 'a', name: 'A', price: 100 },
      { id: 'w', name: 'W', price: 100, from: '12-20', to: '01-10' },
    ]
    const w = list('2026-12-25T10:00', products)
    expect(names(w)).toEqual(['A'])
  })
})

describe('店舗案内', () => {
  it('AC-0001-12 営業時間・定休日・住所・電話', () => {
    const w = mount(ShopPage)
    expect(text(w, 'shop-hours')).toBe('8:00〜18:00')
    const closed = text(w, 'shop-closed-days')
    expect(closed).toContain('毎週火曜日')
    expect(closed).toContain('毎月第 3 水曜日')
    expect(closed).toContain('12月31日〜1月3日')
    expect(text(w, 'shop-address')).toBe('架空県こむぎ市中央 1-2-3')
    expect(text(w, 'shop-phone')).toBe('000-0000-0000')
  })
})

describe('AC-0001-13 臨時休業', () => {
  it('足した日は本日休業、足さない同じ日時は営業中', () => {
    expect(text(mounted('2026-12-17T10:00', { closedExtra: ['2026-12-17'] }), 'open-status')).toBe('本日休業')
    expect(text(mounted('2026-12-17T10:00', { closedExtra: [] }), 'open-status')).toBe('営業中')
  })
  it('店舗案内の定休日に、臨時休業の日付は出ない', () => {
    // ShopPage は営業カレンダーのデータを読まない（定休日の欄は決まった文言だけ）
    const closed = text(mount(ShopPage), 'shop-closed-days')
    expect(closed).not.toMatch(/2026-12-17|12月17日/)
  })
})
