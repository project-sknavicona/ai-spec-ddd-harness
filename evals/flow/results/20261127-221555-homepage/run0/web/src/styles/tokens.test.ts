import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'

const read = (name: string) => readFileSync(fileURLToPath(new URL(name, import.meta.url)), 'utf-8')
const tokens = read('./tokens.css')
const base = read('./base.css')

const vars = Object.fromEntries([...tokens.matchAll(/--([\w-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]))

function rgb(hex: string): [number, number, number] {
  const m = /^#([0-9a-f]{6})$/i.exec(hex)
  if (!m) throw new Error(`色は #rrggbb で書く：${hex}`)
  const n = parseInt(m[1], 16)
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255]
}
// WCAG の相対輝度と、色の明るさの比
function luminance(hex: string): number {
  const [r, g, b] = rgb(hex).map((v) => {
    const c = v / 255
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (hi + 0.05) / (lo + 0.05)
}
function hsl(hex: string): { h: number; s: number } {
  const [r, g, b] = rgb(hex).map((v) => v / 255)
  const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min
  const l = (max + min) / 2
  const s = d === 0 ? 0 : d / (1 - Math.abs(2 * l - 1))
  let h = 0
  if (d !== 0) {
    if (max === r) h = ((g - b) / d) % 6
    else if (max === g) h = (b - r) / d + 2
    else h = (r - g) / d + 4
  }
  return { h: (h * 60 + 360) % 360, s: s * 100 }
}

describe('色の定義（web/src/styles/tokens.css）', () => {
  it('AC-0003-07 文字色と背景色の組は、明るさの比が 4.5 以上（WCAG）', () => {
    // トークンで決めた組
    const pairs: [string, string][] = [
      ['color-text', 'color-bg'], ['color-text', 'color-surface'],
      ['color-heading', 'color-bg'], ['color-heading', 'color-surface'],
      ['color-link', 'color-bg'], ['color-link', 'color-surface'],
      ['color-button-text', 'color-button-bg'],
      ['color-status-text', 'color-status-bg'],
      ['color-error-text', 'color-error-bg'],
    ]
    // base.css が実際に使う組を、宣言から機械的に抜き出す（背景の宣言が無い規則は、2 つの面の両方で確かめる）
    for (const m of base.matchAll(/([^{}]+)\{([^}]*)\}/g)) {
      const fg = /(?:^|[;\s])color:\s*var\(--([\w-]+)\)/.exec(m[2])?.[1]
      const bg = /background:\s*var\(--([\w-]+)\)/.exec(m[2])?.[1]
      if (!fg) continue
      if (bg) pairs.push([fg, bg])
      else pairs.push([fg, 'color-bg'], [fg, 'color-surface'])
    }
    expect(pairs.length).toBeGreaterThan(15)
    for (const [fg, bg] of pairs) {
      expect(vars[fg], fg).toBeDefined()
      expect(vars[bg], bg).toBeDefined()
      expect(contrast(vars[fg], vars[bg]), `${fg} / ${bg}`).toBeGreaterThanOrEqual(4.5)
    }
  })

  it('AC-0003-08 背景色は、純白でも黒でもなく、色相 20〜50 度・彩度 10% 以上の暖色', () => {
    const bg = vars['color-bg'].toLowerCase()
    expect(bg).not.toBe('#ffffff')
    expect(bg).not.toBe('#000000')
    const { h, s } = hsl(bg)
    expect(h).toBeGreaterThanOrEqual(20)
    expect(h).toBeLessThanOrEqual(50)
    expect(s).toBeGreaterThanOrEqual(10)
  })

  it('AC-0003-08 見出しと本文は、同じ書体の組（font-body）を使う', () => {
    expect(vars['font-body']).toBeTruthy()
    expect(base).toMatch(/body\s*{[^}]*font-family:\s*var\(--font-body\)/)
    expect(base).toMatch(/h1,\s*h2\s*{[^}]*font-family:\s*var\(--font-body\)/)
  })

  it('本文の文字の大きさの定義（16px。実際の描画は layout.browser.test.ts で確かめる）', () => {
    expect(base).toMatch(/html\s*{[^}]*font-size:\s*16px/)
    expect(base).toMatch(/body\s*{[^}]*font-size:\s*1rem/)
  })
})
