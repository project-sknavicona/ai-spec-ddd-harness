import { describe, it, expect, afterEach } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createMemoryHistory } from 'vue-router'
import App from '../App.vue'
import { createAppRouter } from './router'

// 時計は 2026-12-14T10:00（日本時間）= UTC の 01:00 に固定する
const clock = () => new Date('2026-12-14T01:00:00Z')

async function open(url: string) {
  const router = createAppRouter(createMemoryHistory())
  await router.push(url)
  await router.isReady()
  const w = mount(App, { props: { clock }, global: { plugins: [router] }, attachTo: document.body })
  await flushPromises()
  return { w, router }
}
const id = (w: ReturnType<typeof mount>, t: string) => w.get(`[data-testid="${t}"]`)
const has = (w: ReturnType<typeof mount>, t: string) => w.find(`[data-testid="${t}"]`).exists()
const NAV = ['nav-home', 'nav-products', 'nav-shop', 'nav-contact']

afterEach(() => {
  document.body.innerHTML = ''
})

describe('画面の行き来', () => {
  it('AC-0003-01 4 つの画面のどれにも、4 つのリンクがあり、押すと移る', async () => {
    const paths: Record<string, string> = {
      'nav-home': '/', 'nav-products': '/products', 'nav-shop': '/shop', 'nav-contact': '/contact',
    }
    for (const start of Object.values(paths)) {
      const { w, router } = await open(start)
      for (const nav of NAV) expect(has(w, nav), `${start} ${nav}`).toBe(true)
      for (const nav of NAV) {
        await id(w, nav).trigger('click')
        await flushPromises()
        expect(router.currentRoute.value.path).toBe(paths[nav])
      }
    }
  })

  it('AC-0003-02 存在しない場所は「ページが見つかりません」とリンクを出す', async () => {
    const { w } = await open('/unknown')
    expect(w.text()).toContain('ページが見つかりません')
    for (const nav of NAV) expect(has(w, nav)).toBe(true)
  })
})

describe('now による日時の差し替え', () => {
  it('時計は UTC で動く（日本時間ではない）', () => {
    expect(new Date().getTimezoneOffset()).toBe(0)
  })

  it('AC-0003-03 12-14T10:00 から 4 画面を順に押して回り、now が付いたまま、その日時で判定される', async () => {
    const { w, router } = await open('/?now=2026-12-14T10:00')
    expect(id(w, 'open-status').text()).toBe('営業中')
    // 商品
    await id(w, 'nav-products').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.query.now).toBe('2026-12-14T10:00')
    expect(w.findAll('[data-testid="product-name"]').map((e) => e.text())).toContain('シュトーレン')
    expect(w.findAll('[data-testid="product-item"]')).toHaveLength(5)
    // 店舗案内
    await id(w, 'nav-shop').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.query.now).toBe('2026-12-14T10:00')
    // お問い合わせ
    await id(w, 'nav-contact').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.query.now).toBe('2026-12-14T10:00')
    await id(w, 'contact-name').setValue('山田')
    await id(w, 'contact-email').setValue('a@example.com')
    await id(w, 'contact-message').setValue('本文')
    await id(w, 'contact-submit').trigger('click')
    expect(id(w, 'contact-reply-by').attributes('data-date')).toBe('2026-12-19')
    // トップへ戻る
    await id(w, 'nav-home').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.query.now).toBe('2026-12-14T10:00')
    expect(id(w, 'open-status').text()).toBe('営業中')
  })

  it('AC-0003-03 時計と違う日時（休みの日）でも、移った先で now が判定に効く', async () => {
    const { w, router } = await open('/?now=2026-12-15T10:00') // 時計は 12-14（営業日）
    expect(id(w, 'open-status').text()).toBe('本日休業')
    await id(w, 'nav-products').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.query.now).toBe('2026-12-15T10:00')
    await id(w, 'nav-home').trigger('click')
    await flushPromises()
    expect(id(w, 'open-status').text()).toBe('本日休業')
    const a = await open('/products?now=2026-11-30T10:00')
    expect(a.w.findAll('[data-testid="product-item"]')).toHaveLength(4)
  })

  it('AC-0003-04 now が無い・正しくないときは時計の日時（日本時間）で判定し、エラーも警告も出ない', async () => {
    const errors: unknown[] = []
    const origError = console.error
    const origWarn = console.warn
    console.error = (...a: unknown[]) => errors.push(a)
    console.warn = (...a: unknown[]) => errors.push(a)
    try {
      for (const q of ['', '?now=abc', '?now=2026-02-30T10:00', '?now=2026-12-14', '?now=2026-12-14T25:00']) {
        const { w, router } = await open(`/${q}`)
        expect(id(w, 'open-status').text(), q).toBe('営業中')
        await id(w, 'nav-products').trigger('click')
        await flushPromises()
        expect(router.currentRoute.value.query.now, q).toBeUndefined()
      }
    } finally {
      console.error = origError
      console.warn = origWarn
    }
    expect(errors).toEqual([])
  })

  it('AC-0003-05 now は日本時間の日時として使う（時計が営業時間外でも、now の 17:59 は営業中）', async () => {
    const lateClock = () => new Date('2026-12-14T12:00:00Z') // 日本時間 21:00（営業時間外）
    const openWith = async (url: string) => {
      const router = createAppRouter(createMemoryHistory())
      await router.push(url)
      await router.isReady()
      const w = mount(App, { props: { clock: lateClock }, global: { plugins: [router] }, attachTo: document.body })
      await flushPromises()
      return w
    }
    expect(id(await openWith('/'), 'open-status').text()).toBe('営業時間外')
    expect(id(await openWith('/?now=2026-12-14T17:59'), 'open-status').text()).toBe('営業中')
    expect(id(await openWith('/?now=2026-12-14T18:00'), 'open-status').text()).toBe('営業時間外')
  })

  it('受付日は、画面を開いた時点でなく、送信した時点の日時を取る', async () => {
    let t = new Date('2026-12-14T01:00:00Z') // 開いた時点：日本時間 12-14 10:00（この日に送れば目安は 12-19）
    const router = createAppRouter(createMemoryHistory())
    await router.push('/contact')
    await router.isReady()
    const w = mount(App, { props: { clock: () => t }, global: { plugins: [router] }, attachTo: document.body })
    await flushPromises()
    await id(w, 'contact-name').setValue('山田')
    await id(w, 'contact-email').setValue('a@example.com')
    await id(w, 'contact-message').setValue('本文')
    t = new Date('2026-12-17T15:30:00Z') // 開いたまま日付がまたぎ、送信は日本時間 12-18 00:30
    await id(w, 'contact-submit').trigger('click')
    // 12-18（金）受付 → 19（土）・20（日）・21（月）が 1〜3 日目
    expect(id(w, 'contact-reply-by').attributes('data-date')).toBe('2026-12-21')
  })
})

describe('AC-0003-09 写真は使わない', () => {
  it('4 つの画面に img 要素が無い', async () => {
    for (const path of ['/', '/products', '/shop', '/contact']) {
      const { w } = await open(path)
      expect(w.findAll('img'), path).toHaveLength(0)
    }
  })
})
