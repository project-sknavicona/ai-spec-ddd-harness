import { describe, it, expect } from 'vitest'
import { mount } from '@vue/test-utils'
import ShopView from '../../src/shop/ShopView.vue'

const text = (id: string) => mount(ShopView).get(`[data-testid="${id}"]`).text()

describe('FEAT-0002 店舗案内', () => {
  it('AC-0002-01 営業時間は 8:00〜18:00 と 18:00 閉店を含む', () => {
    const t = text('shop-hours')
    expect(t).toContain('8:00〜18:00')
    expect(t).toContain('18:00 閉店')
  })
  it('AC-0002-02 定休日は毎週火曜日・毎月第3水曜日・12月31日〜1月3日を含む', () => {
    const t = text('shop-closed-days')
    expect(t).toContain('毎週火曜日')
    expect(t).toContain('毎月第3水曜日')
    expect(t).toContain('12月31日〜1月3日')
  })
  it('AC-0002-03 祝日に関係なく曜日と日付で決まることが書かれている', () => {
    expect(text('shop-closed-days')).toContain('祝日に関係なく、曜日と日付で決まります')
  })
  it('AC-0002-04 住所を含む', () => {
    expect(text('shop-address')).toContain('架空県こむぎ市中央 1-2-3')
  })
})
