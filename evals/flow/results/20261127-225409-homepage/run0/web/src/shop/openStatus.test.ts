import { describe, expect, it } from 'vitest'
import { openStatusAt } from './openStatus'

describe('FEAT-0001 トップで、今日の店の状態を知る', () => {
  it('AC-0001-01: 2026-12-14T10:00 は「営業中」', () => {
    expect(openStatusAt('2026-12-14T10:00')).toBe('open')
  })
  it('AC-0001-02: 2026-12-17T17:59 は「営業中」', () => {
    expect(openStatusAt('2026-12-17T17:59')).toBe('open')
  })
  it('AC-0001-03: 2026-12-14T18:00 は「営業時間外」', () => {
    expect(openStatusAt('2026-12-14T18:00')).toBe('afterHours')
  })
  it('AC-0001-04: 2026-12-14T07:59 は「営業時間外」', () => {
    expect(openStatusAt('2026-12-14T07:59')).toBe('afterHours')
  })
  it('AC-0001-05: 2026-12-15T10:00 は「本日休業」', () => {
    expect(openStatusAt('2026-12-15T10:00')).toBe('closedDay')
  })
  it('AC-0001-06: 2026-12-16T10:00 は「本日休業」', () => {
    expect(openStatusAt('2026-12-16T10:00')).toBe('closedDay')
  })
  it('AC-0001-07: 2026-12-09T10:00 は「営業中」', () => {
    expect(openStatusAt('2026-12-09T10:00')).toBe('open')
  })
  it('AC-0001-08: 2026-12-23T10:00 は「営業中」', () => {
    expect(openStatusAt('2026-12-23T10:00')).toBe('open')
  })
  it('AC-0001-09: 2026-12-31T10:00 は「本日休業」', () => {
    expect(openStatusAt('2026-12-31T10:00')).toBe('closedDay')
  })
  it('AC-0001-10: 2027-01-03T10:00 は「本日休業」', () => {
    expect(openStatusAt('2027-01-03T10:00')).toBe('closedDay')
  })
  it('AC-0001-11: 2027-01-04T10:00 は「営業中」', () => {
    expect(openStatusAt('2027-01-04T10:00')).toBe('open')
  })
  it('AC-0001-12: 2026-12-14T08:00 は「営業中」', () => {
    expect(openStatusAt('2026-12-14T08:00')).toBe('open')
  })
  it('AC-0001-13: 2026-12-15T20:00 は「本日休業」', () => {
    expect(openStatusAt('2026-12-15T20:00')).toBe('closedDay')
  })
  it('AC-0001-14: 2026-12-30T10:00 は「営業中」', () => {
    expect(openStatusAt('2026-12-30T10:00')).toBe('open')
  })
  it('AC-0001-15: 2026-04-15T10:00 は「本日休業」', () => {
    expect(openStatusAt('2026-04-15T10:00')).toBe('closedDay')
  })
  it('AC-0001-16: 2026-01-21T10:00 は「本日休業」', () => {
    expect(openStatusAt('2026-01-21T10:00')).toBe('closedDay')
  })
  it('AC-0001-17: 2026-04-08T10:00 は「営業中」', () => {
    expect(openStatusAt('2026-04-08T10:00')).toBe('open')
  })
  it('AC-0001-18: 2026-10-14T10:00 は「営業中」', () => {
    expect(openStatusAt('2026-10-14T10:00')).toBe('open')
  })
  it('AC-0001-19: 2026-07-22T10:00 は「営業中」', () => {
    expect(openStatusAt('2026-07-22T10:00')).toBe('open')
  })
})
