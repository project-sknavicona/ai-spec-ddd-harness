import { describe, it, expect } from 'vitest'
import { mount } from '@vue/test-utils'
import { parseJst } from '../../src/shop/jst'
import OpenStatus from '../../src/shop/OpenStatus.vue'

const view = (s: string) => mount(OpenStatus, { props: { now: parseJst(s)! } })
const text = (s: string) => view(s).get('[data-testid="open-status"]').text()

describe('FEAT-0001 open-status の表示', () => {
  it('AC-0001-01 営業中と出る', () => {
    expect(text('2026-12-14T10:00')).toContain('営業中')
  })
  it('AC-0001-06 本日休業と出る', () => {
    expect(text('2026-12-15T10:00')).toContain('本日休業')
  })
  it('AC-0001-14 休業日の夜は営業時間外と出ない', () => {
    const t = text('2026-12-15T19:00')
    expect(t).toContain('本日休業')
    expect(t).not.toContain('営業時間外')
  })
  it('AC-0001-16 営業時間外と次の営業日時が出る', () => {
    const t = text('2026-12-14T19:00')
    expect(t).toContain('営業時間外')
    expect(t).toContain('12月17日（木）8:00')
  })
  it('AC-0001-17 開店前は同じ日の 8:00 が出る', () => {
    expect(text('2026-12-14T07:00')).toContain('12月14日（月）8:00')
  })
  it('AC-0001-18 年末の本日休業と 1/4 が出る', () => {
    const t = text('2026-12-31T10:00')
    expect(t).toContain('本日休業')
    expect(t).toContain('1月4日（月）8:00')
  })
  it('AC-0001-19 営業中は次の営業日時が出ない', () => {
    const w = view('2026-12-14T10:00')
    expect(w.find('.open-status__next').exists()).toBe(false)
    expect(w.get('[data-testid="open-status"]').text()).not.toMatch(/\d+月\d+日/)
  })
  it('AC-0001-02 7:59 は営業時間外と出る', () => {
    expect(text('2026-12-14T07:59')).toContain('営業時間外')
  })
  it('AC-0001-03 8:00 は営業中と出る', () => {
    expect(text('2026-12-14T08:00')).toContain('営業中')
  })
  it('AC-0001-04 17:59 は営業中と出る', () => {
    expect(text('2026-12-14T17:59')).toContain('営業中')
  })
  it('AC-0001-05 18:00 は営業時間外と出る', () => {
    expect(text('2026-12-14T18:00')).toContain('営業時間外')
  })
  it('AC-0001-07 第 3 水曜は本日休業と出る', () => {
    expect(text('2026-12-16T10:00')).toContain('本日休業')
  })
  it('AC-0001-09 12/31 は本日休業と出る', () => {
    expect(text('2026-12-31T10:00')).toContain('本日休業')
  })
  it('AC-0001-12 祝日の月曜は営業中と出る', () => {
    expect(text('2026-11-23T10:00')).toContain('営業中')
  })
  it('AC-0001-20 火曜と年末年始が重なる日は本日休業と出る', () => {
    expect(text('2030-12-31T10:00')).toContain('本日休業')
  })
})
