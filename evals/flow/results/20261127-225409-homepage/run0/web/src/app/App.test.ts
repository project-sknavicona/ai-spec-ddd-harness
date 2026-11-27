import { afterEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import { createRouter, createMemoryHistory } from 'vue-router'
import { appRoutes } from '../routes'
import App from './App.vue'

const T = (id: string) => `[data-testid="${id}"]`

async function open(path: string, devMode = true) {
  const router = createRouter({ history: createMemoryHistory(), routes: appRoutes(devMode) })
  router.push(path)
  await router.isReady()
  const w = mount(App, { props: { devMode }, global: { plugins: [router] }, attachTo: document.body })
  return { w, router }
}

afterEach(() => vi.useRealTimers())

describe('FEAT-0005 画面を移る・確認用に日時を差し替える', () => {
  it('AC-0005-01: どの画面にも 4 つの入口があり、押すと、それぞれの画面へ移る', async () => {
    for (const start of ['/', '/products', '/shop', '/contact']) {
      const { w, router } = await open(start)
      for (const id of ['nav-home', 'nav-products', 'nav-shop', 'nav-contact']) {
        expect(w.find(T(id)).exists()).toBe(true)
      }
      const targets: [string, string][] = [['nav-home', '/'], ['nav-products', '/products'], ['nav-shop', '/shop'], ['nav-contact', '/contact']]
      for (const [id, path] of targets) {
        await w.get(T(id)).trigger('click')
        await flushPromises()
        expect(router.currentRoute.value.path).toBe(path)
      }
      w.unmount()
    }
  })

  it('AC-0005-02: now は、画面を移っても引き継がれる', async () => {
    const { w, router } = await open('/?now=2026-12-15T10:00')
    for (const [id, path] of [['nav-products', '/products'], ['nav-shop', '/shop'], ['nav-contact', '/contact'], ['nav-home', '/']] as const) {
      await w.get(T(id)).trigger('click')
      await flushPromises()
      expect(router.currentRoute.value.path).toBe(path)
      expect(router.currentRoute.value.query.now).toBe('2026-12-15T10:00')
    }
    expect(w.get(T('open-status')).text()).toBe('本日休業')
  })

  it('AC-0005-03: /products?now=2026-12-01T10:00 は、シュトーレンを含む 5 つを出す', async () => {
    const { w } = await open('/products?now=2026-12-01T10:00')
    expect(w.findAll(T('product-item'))).toHaveLength(5)
    expect(w.text()).toContain('シュトーレン')
  })

  it('AC-0005-04: 形が正しくない now や、存在しない日時の now は無視される', async () => {
    vi.useFakeTimers({ toFake: ['Date'] })
    vi.setSystemTime(new Date('2026-12-14T01:00:00Z')) // 日本時間 2026-12-14T10:00
    for (const bad of ['でたらめ', '2026-02-30T10:00', '2026-12-14T25:00']) {
      const { w } = await open(`/?now=${encodeURIComponent(bad)}`)
      expect(w.get(T('open-status')).text()).toBe('営業中')
      const plain = await open('/')
      expect(w.get(T('open-status')).text()).toBe(plain.w.get(T('open-status')).text())
      // 正しくない now は、移った先にも引き継がない
      expect(w.get(T('nav-products')).attributes('href')).toBe('/products')
      w.unmount()
    }
  })

  it('AC-0005-05: 公開用のビルドでは now は無視される', async () => {
    vi.useFakeTimers({ toFake: ['Date'] })
    vi.setSystemTime(new Date('2026-12-14T01:00:00Z')) // 日本時間 2026-12-14T10:00
    const { w } = await open('/?now=2026-12-15T10:00', false)
    expect(w.get(T('open-status')).text()).toBe('営業中')
    expect(w.get(T('nav-products')).attributes('href')).toBe('/products')
  })
})
