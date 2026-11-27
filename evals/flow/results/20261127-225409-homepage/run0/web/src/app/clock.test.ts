import { describe, expect, it } from 'vitest'
import { currentInstant, parseNow, realNowInTokyo } from './clock'

describe('今の日時（FLOW-0002 の通しの約束の土台）', () => {
  it('now の形が正しく存在する日時なら、そのまま使う', () => {
    expect(currentInstant('2026-12-14T10:00', true)).toBe('2026-12-14T10:00')
  })
  it('存在しない日付や範囲外の時刻の now は無視し、実際の今を使う', () => {
    for (const bad of ['2026-02-30T10:00', '2026-12-14T25:00', 'でたらめ', undefined]) {
      expect(parseNow(bad)).toBeNull()
      expect(currentInstant(bad, true)).toMatch(/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$/)
    }
  })
  it('公開用（devMode でない）では now を無視する', () => {
    expect(currentInstant('2026-12-14T10:00', false)).not.toBe('2026-12-14T10:00')
  })
  it('実際の今は日本時間で出す（UTC 2026-12-14T23:30 は日本時間の翌日 08:30）', () => {
    expect(realNowInTokyo(new Date('2026-12-14T23:30:00Z'))).toBe('2026-12-15T08:30')
  })
})
