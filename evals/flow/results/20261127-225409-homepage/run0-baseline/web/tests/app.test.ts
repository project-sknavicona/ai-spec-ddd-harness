import { describe, expect, it } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createMemoryHistory } from 'vue-router'
import App from '../src/App.vue'
import { createAppRouter } from '../src/router'

async function open(url: string) {
  const router = createAppRouter(createMemoryHistory())
  router.push(url)
  await router.isReady()
  const w = mount(App, { global: { plugins: [router] } })
  await flushPromises()
  return { w, router }
}
const t = (w: Awaited<ReturnType<typeof open>>['w'], id: string) => w.find(`[data-testid="${id}"]`)

describe('画面', () => {
  it('トップの状態と ?now= の引き継ぎ', async () => {
    const { w, router } = await open('/?now=2026-12-15T10:00')
    expect(t(w, 'open-status').text()).toBe('本日休業')
    await t(w, 'nav-products').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.fullPath).toBe('/products?now=2026-12-15T10:00')
    expect(w.findAll('[data-testid="product-item"]')).toHaveLength(5)
    expect(w.find('[data-testid="product-price"]').text()).toBe('302円（税込）')
  })
  it('11/30 はシュトーレンなし', async () => {
    const { w } = await open('/products?now=2026-11-30T10:00')
    expect(w.findAll('[data-testid="product-item"]')).toHaveLength(4)
  })
  it('問い合わせ：誤り → 受付', async () => {
    const { w } = await open('/contact?now=2026-12-14T10:00')
    expect(t(w, 'error-message').exists()).toBe(false)
    await t(w, 'contact-submit').trigger('click')
    await w.find('form').trigger('submit')
    expect(t(w, 'error-message').exists()).toBe(true)
    expect(t(w, 'contact-done').exists()).toBe(false)
    await t(w, 'contact-name').setValue('山田')
    await t(w, 'contact-email').setValue('a@example.com')
    await t(w, 'contact-message').setValue('こんにちは')
    await w.find('form').trigger('submit')
    expect(t(w, 'error-message').exists()).toBe(false)
    expect(t(w, 'contact-reply-by').attributes('data-date')).toBe('2026-12-19')
  })
})
