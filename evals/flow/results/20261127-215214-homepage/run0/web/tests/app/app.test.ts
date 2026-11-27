import { describe, it, expect, vi, afterEach } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createMemoryHistory } from 'vue-router'
import { readFileSync, readdirSync } from 'node:fs'
import { resolve } from 'node:path'
import App from '../../src/App.vue'
import { createAppRouter } from '../../src/router'

const T = (id: string) => `[data-testid="${id}"]`

async function open(url: string) {
  const router = createAppRouter(createMemoryHistory())
  await router.push(url)
  await router.isReady()
  const w = mount(App, { global: { plugins: [router] } })
  await flushPromises()
  return { w, router }
}

afterEach(() => vi.useRealTimers())

describe('FEAT-0005 移動', () => {
  it('AC-0005-01 どの画面にも 4 つの入り口があり、押すと各画面へ移る', async () => {
    for (const start of ['/', '/products', '/shop', '/contact']) {
      const { w, router } = await open(start)
      for (const [id, path] of [
        ['nav-home', '/'],
        ['nav-products', '/products'],
        ['nav-shop', '/shop'],
        ['nav-contact', '/contact'],
      ]) {
        expect(w.find(T(id)).exists()).toBe(true)
        await w.get(T(id)).trigger('click')
        await flushPromises()
        expect(router.currentRoute.value.path).toBe(path)
      }
    }
  })
})

describe('FEAT-0005 時刻の差し替え', () => {
  it('AC-0005-02 now は、画面を移っても引き継がれる', async () => {
    const { w, router } = await open('/?now=2026-12-14T19:00')
    for (const id of ['nav-products', 'nav-shop', 'nav-contact', 'nav-home']) {
      await w.get(T(id)).trigger('click')
      await flushPromises()
      expect(router.currentRoute.value.query.now).toBe('2026-12-14T19:00')
    }
    expect(w.get(T('open-status')).text()).toContain('営業時間外') // 移った先でも now が効いている
    await w.get(T('nav-products')).trigger('click')
    await flushPromises()
    expect(w.findAll(T('product-name')).map((n) => n.text())).toContain('シュトーレン') // 実際の今（11 月）ではなく、引き継いだ 12/14 が使われている
  })
  it('AC-0005-03 now は日本時間として読む', async () => {
    const { w } = await open('/?now=2026-12-15T10:00')
    expect(w.get(T('open-status')).text()).toContain('本日休業')
  })
  it('AC-0005-03 now は日本時間として読む（UTC と読めば火曜になる月曜 23:00）', async () => {
    const { w } = await open('/?now=2026-12-14T23:00')
    const text = w.get(T('open-status')).text()
    expect(text).toContain('営業時間外')
    expect(text).not.toContain('本日休業')
  })
  it('AC-0005-04 now が読めない値なら、実際の今の日時を使う', async () => {
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2026-12-14T01:00:00Z')) // 日本時間の月曜 10:00
    const { w } = await open('/?now=abc')
    expect(w.get(T('open-status')).text()).toContain('営業中')
  })
  it('AC-0005-05 now が無いとき、世界協定時 12/14 16:00 は日本時間の 12/15（火曜）で本日休業', async () => {
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2026-12-14T16:00:00Z'))
    const { w } = await open('/')
    expect(w.get(T('open-status')).text()).toContain('本日休業')
  })
  it('AC-0005-05 now が無いとき、問い合わせの受け付けた日も日本時間の暦日（世界協定時 11/30 16:00 → 12/1 → 返信の目安 12/4）', async () => {
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2026-11-30T16:00:00Z'))
    const { w } = await open('/contact')
    await w.get(T('contact-name')).setValue('山田太郎')
    await w.get(T('contact-email')).setValue('taro@example.com')
    await w.get(T('contact-message')).setValue('予約はできますか')
    await w.get('form').trigger('submit')
    expect(w.get(T('contact-reply-by')).attributes('data-date')).toBe('2026-12-04')
  })
  it('AC-0005-06 now が無いとき、世界協定時 11/30 16:00 は日本時間の 12/1 で、シュトーレンが出る', async () => {
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2026-11-30T16:00:00Z'))
    const { w } = await open('/products')
    expect(w.findAll(T('product-name')).map((n) => n.text())).toContain('シュトーレン')
  })
  it('画面全体を組み立てても、open-status はナビゲーションの外にある', async () => {
    const { w } = await open('/?now=2026-12-14T10:00')
    expect(w.find('nav [data-testid="open-status"]').exists()).toBe(false)
    expect(w.find(T('open-status')).exists()).toBe(true)
  })
})

const src = resolve(__dirname, '../../src')
const vueFiles = (dir: string): string[] =>
  readdirSync(dir, { withFileTypes: true }).flatMap((e) =>
    e.isDirectory() ? vueFiles(resolve(dir, e.name)) : e.name.endsWith('.vue') ? [resolve(dir, e.name)] : [],
  )
const vueStyles = vueFiles(src)
  .flatMap((f) => [...readFileSync(f, 'utf-8').matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((m) => m[1]))
  .join('\n')
const css = readFileSync(resolve(src, 'style.css'), 'utf-8')
const allCss = css + '\n' + vueStyles
const html = readFileSync(resolve(__dirname, '../../index.html'), 'utf-8')

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) =>
    c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4,
  )
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
const contrast = (a: string, b: string) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x)
  return (hi + 0.05) / (lo + 0.05)
}
const variable = (name: string) => {
  const m = new RegExp(`--${name}:\\s*(#[0-9a-fA-F]{6})`).exec(css)
  if (!m) throw new Error(`--${name} が style.css に無い`)
  return m[1]
}

describe('FEAT-0005 見た目', () => {
  it('AC-0005-07 375 px を超える固定の幅が無く、長い語を折り返す指定がある', () => {
    const widths = [...allCss.matchAll(/(?<![-\w])(?:min-)?width:\s*(\d+(?:\.\d+)?)px/g)].map((m) => Number(m[1]))
    expect(widths.filter((w) => w > 375)).toEqual([])
    expect(allCss).toMatch(/overflow-wrap:\s*(anywhere|break-word)/)
  })
  it('AC-0005-08 文字と背景のコントラスト比は 4.5 以上（本文・リンク・ナビ・誤り・ボタン）', () => {
    const pairs: [string, string][] = [
      ['text', 'bg'],
      ['link', 'bg'],
      ['nav-text', 'nav-bg'],
      ['error-text', 'error-bg'],
      ['button-text', 'button-bg'],
      ['text', 'card-bg'],
      ['link', 'card-bg'],
    ]
    for (const [fg, bg] of pairs) {
      expect(contrast(variable(fg), variable(bg)), `${fg} / ${bg}`).toBeGreaterThanOrEqual(4.5)
    }
  })
  it('AC-0005-09 ページに viewport の指定（width=device-width）がある', () => {
    expect(html).toMatch(/<meta[^>]+name="viewport"[^>]+width=device-width/)
  })
})
