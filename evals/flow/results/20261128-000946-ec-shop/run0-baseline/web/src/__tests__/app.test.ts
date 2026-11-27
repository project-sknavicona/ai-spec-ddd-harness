import { beforeEach, describe, expect, it } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createMemoryHistory } from 'vue-router'
import App from '../App.vue'
import { createAppRouter } from '../router'
import { cart } from '../lib/cart'
import { clearError } from '../lib/notice'

const t = (id: string) => `[data-testid="${id}"]`

async function open(path: string) {
  const router = createAppRouter(createMemoryHistory())
  router.push(path)
  await router.isReady()
  const w = mount(App, { global: { plugins: [router] }, attachTo: document.body })
  await flushPromises()
  return { w, router }
}

beforeEach(() => {
  document.body.innerHTML = ''
  localStorage.clear()
  cart.clear()
  clearError()
})

describe('画面', () => {
  it('一覧：セール中は元の値段も出る。now は引き継ぐ', async () => {
    const { w, router } = await open('/?now=2026-12-10T12:00')
    expect(w.findAll(t('product-card'))).toHaveLength(6)
    expect(w.text()).toContain('1,980 円（税込）')
    expect(w.text()).toContain('2,579 円（税込）')
    await w.find(t('nav-cart')).trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.query.now).toBe('2026-12-10T12:00')
  })

  it('商品：売り切れのサイズは押せない。選ばずに入れるとエラー', async () => {
    const { w } = await open('/products/oversize-shirt')
    const m = w.find('[data-size="M"]')
    expect((m.element as HTMLButtonElement).disabled).toBe(true)
    await w.find(t('add-to-cart')).trigger('click')
    expect(w.find(t('error-message')).text()).toContain('サイズ')
    expect(cart.count.value).toBe(0)
  })

  it('商品：全サイズ売り切れ', async () => {
    const { w } = await open('/products/leather-sneaker')
    expect(w.find(t('sold-out')).exists()).toBe(true)
    expect((w.find(t('add-to-cart')).element as HTMLButtonElement).disabled).toBe(true)
  })

  it('買い物の流れ：入れる→まとまる→上限→注文', async () => {
    const { w, router } = await open('/products/oversize-shirt?now=2026-11-27T10:00')
    await w.find('[data-size="S"]').trigger('click')
    await w.find(t('quantity')).setValue('2')
    await w.find(t('add-to-cart')).trigger('click')
    expect(w.find(t('error-message')).exists()).toBe(false)
    await w.find(t('quantity')).setValue('2') // 合計 4 > 在庫 3
    await w.find(t('add-to-cart')).trigger('click')
    expect(w.find(t('error-message')).text()).toContain('在庫')
    expect(cart.count.value).toBe(2)

    await w.find(t('nav-cart')).trigger('click')
    await flushPromises()
    expect(w.findAll(t('cart-item'))).toHaveLength(1)
    expect(w.find(t('cart-item-qty')).text()).toBe('2')
    expect(w.find(t('cart-item-subtotal')).text()).toBe('17,160 円（税込）')
    expect(w.find(t('cart-shipping')).text()).toBe('0 円（税込）')
    expect(w.find(t('cart-total')).text()).toBe('17,160 円（税込）')
    expect(JSON.parse(localStorage.getItem('orbit-supply-cart')!)).toHaveLength(1)

    await w.find(t('checkout-link')).trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/checkout')
    await w.find(t('checkout-submit')).trigger('submit')
    expect(w.find(t('error-message')).text()).toContain('お名前')
    expect(w.find(t('order-done')).exists()).toBe(false)

    await w.find(t('checkout-name')).setValue('山田 太郎')
    await w.find(t('checkout-postal')).setValue('1234567')
    await w.find(t('checkout-address')).setValue('東京都')
    await w.find(t('checkout-email')).setValue('a@example.com')
    await w.find(t('checkout-submit')).trigger('submit')
    expect(w.find(t('order-done')).exists()).toBe(true)
    expect(w.find(t('order-total')).text()).toBe('17,160 円（税込）')
    expect(cart.count.value).toBe(0)
  })

  it('送料：5,500 円未満は 550 円', async () => {
    const { w } = await open('/products/socks-3p')
    await w.find('[data-size="FREE"]').trigger('click')
    await w.find(t('add-to-cart')).trigger('click')
    await w.find(t('nav-cart')).trigger('click')
    await flushPromises()
    expect(w.find(t('cart-subtotal')).text()).toBe('1,320 円（税込）')
    expect(w.find(t('cart-shipping')).text()).toBe('550 円（税込）')
    expect(w.find(t('cart-total')).text()).toBe('1,870 円（税込）')
  })
})
