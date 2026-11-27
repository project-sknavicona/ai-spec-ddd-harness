import { describe, it, expect, beforeEach } from 'vitest'
import { mount, flushPromises, type VueWrapper } from '@vue/test-utils'
import App from '../../app/App.vue'
import { buildMemoryRouter } from '../../app/router'
import { clearCart } from '../application/cartStore'

async function open(path: string) {
  const router = buildMemoryRouter()
  router.push(path)
  await router.isReady()
  const wrapper = mount(App, { global: { plugins: [router] } })
  await flushPromises()
  return { wrapper, router }
}

async function addFromProductPage(w: VueWrapper, size: string | null, quantity: string) {
  if (size) {
    await w.get(`[data-testid="size-option"][data-size="${size}"]`).trigger('click')
  }
  await w.get('[data-testid="quantity"]').setValue(quantity)
  await w.get('form').trigger('submit')
  await flushPromises()
}

const text = (w: VueWrapper, id: string) => w.get(`[data-testid="${id}"]`).text()

beforeEach(() => {
  sessionStorage.clear()
  clearCart()
})

describe('FEAT-0002 カート（画面）', () => {
  it('AC-0002-01 在庫 1 のサイズは、2 点目を入れようとすると、在庫の知らせが出る', async () => {
    const { wrapper } = await open('/products/wide-denim?now=2026-11-27T12:00')
    await addFromProductPage(wrapper, '32', '1')
    expect(wrapper.find('[data-testid="error-message"]').exists()).toBe(false)
    await addFromProductPage(wrapper, '32', '1')
    expect(text(wrapper, 'error-message')).toContain('在庫は 1 点まで')
    await wrapper.get('[data-testid="nav-cart"]').trigger('click')
    await flushPromises()
    expect(text(wrapper, 'cart-item-qty')).toBe('1')
  })

  it('AC-0002-02 すでにカートにある分も数えて、5 点までの知らせが出る', async () => {
    const { wrapper } = await open('/products/socks-3p?now=2026-11-27T12:00')
    await addFromProductPage(wrapper, 'FREE', '3')
    await addFromProductPage(wrapper, 'FREE', '3')
    expect(text(wrapper, 'error-message')).toContain('5 点まで')
  })

  it('AC-0002-04 数量が 1 以上の整数でないときは、入らず、知らせが出る', async () => {
    for (const bad of ['0', '1.5', '']) {
      const { wrapper } = await open('/products/socks-3p?now=2026-11-27T12:00')
      await addFromProductPage(wrapper, 'FREE', bad)
      expect(text(wrapper, 'error-message')).toContain('1 以上の整数')
      expect(wrapper.get('[data-testid="nav-cart"]').text()).toBe('カート') // 点数のバッジが出ない＝入っていない
      expect(sessionStorage.getItem('orbit-supply-cart') ?? '[]').toBe('[]')
    }
  })

  it('AC-0002-04 サイズを選ばずに入れようとすると、知らせが出る', async () => {
    const { wrapper } = await open('/products/oversize-shirt?now=2026-11-27T12:00')
    await addFromProductPage(wrapper, null, '1')
    expect(text(wrapper, 'error-message')).toContain('サイズを選んでください')
  })

  it('AC-0002-05 小計・商品合計・送料・お支払い合計が出る', async () => {
    const { wrapper } = await open('/products/oversize-shirt?now=2026-11-27T12:00')
    await addFromProductPage(wrapper, 'S', '2')
    await wrapper.get('[data-testid="nav-cart"]').trigger('click')
    await flushPromises()
    expect(text(wrapper, 'cart-item-name')).toBe('オーバーサイズシャツ')
    expect(text(wrapper, 'cart-item-subtotal')).toContain('17,160 円')
    expect(text(wrapper, 'cart-subtotal')).toContain('17,160 円')
    expect(text(wrapper, 'cart-shipping')).toContain('0 円')
    expect(text(wrapper, 'cart-total')).toContain('17,160 円')
  })

  it('AC-0002-06 商品合計が 5,500 円に届かないと、送料 550 円が付く', async () => {
    const { wrapper } = await open('/products/socks-3p?now=2026-11-27T12:00')
    await addFromProductPage(wrapper, 'FREE', '1')
    await wrapper.get('[data-testid="nav-cart"]').trigger('click')
    await flushPromises()
    expect(text(wrapper, 'cart-subtotal')).toContain('1,320 円')
    expect(text(wrapper, 'cart-shipping')).toContain('550 円')
    expect(text(wrapper, 'cart-total')).toContain('1,870 円')
  })

  it('AC-0002-09 空のカートは、送料 0 円・合計 0 円で、注文へ進む操作は使えない', async () => {
    const { wrapper } = await open('/cart?now=2026-11-27T12:00')
    expect(wrapper.findAll('[data-testid="cart-item"]')).toHaveLength(0)
    expect(text(wrapper, 'cart-shipping')).toContain('0 円')
    expect(text(wrapper, 'cart-total')).toContain('0 円')
    expect(wrapper.get('[data-testid="checkout-link"]').attributes('disabled')).toBeDefined()
  })

  it('AC-0002-10 カートを開いた時点の日時で、単価を計算し直す。now は画面を移っても引き継がれる', async () => {
    const { wrapper, router } = await open('/products/wool-cap?now=2026-12-09T12:00')
    await addFromProductPage(wrapper, 'FREE', '1')
    await router.push('/cart?now=2026-12-10T12:00')
    await flushPromises()
    expect(text(wrapper, 'cart-item-subtotal')).toContain('1,980 円')
    expect(text(wrapper, 'cart-total')).toContain('2,530 円')
    await wrapper.get('[data-testid="nav-home"]').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.query.now).toBe('2026-12-10T12:00')
  })

  it('AC-0002-11 カートの中で数量を変えるとき、5 点までの知らせが出る', async () => {
    const { wrapper } = await open('/products/socks-3p?now=2026-11-27T12:00')
    await addFromProductPage(wrapper, 'FREE', '5')
    await wrapper.get('[data-testid="nav-cart"]').trigger('click')
    await flushPromises()
    // 6 にしようとすると、知らせが出て 5 のまま
    await wrapper.get('button[aria-label="数量を増やす"]').trigger('click')
    expect(text(wrapper, 'error-message')).toContain('5 点まで')
    expect(text(wrapper, 'cart-item-qty')).toBe('5')
    // 5 から 2 まで減らすと、小計は 2,640 円（数量の変更は 1 点ずつ）
    for (let i = 0; i < 3; i++) await wrapper.get('button[aria-label="数量を減らす"]').trigger('click')
    expect(text(wrapper, 'cart-item-qty')).toBe('2')
    expect(text(wrapper, 'cart-item-subtotal')).toContain('2,640 円')
    expect(wrapper.find('[data-testid="error-message"]').exists()).toBe(false)
  })

  it('AC-0002-12 行を削除すると、その行だけが残らなくなる', async () => {
    const { wrapper, router } = await open('/products/socks-3p?now=2026-11-27T12:00')
    await addFromProductPage(wrapper, 'FREE', '1')
    await router.push('/products/canvas-tote?now=2026-11-27T12:00')
    await flushPromises()
    await addFromProductPage(wrapper, 'FREE', '1')
    await router.push('/cart?now=2026-11-27T12:00')
    await flushPromises()
    expect(wrapper.findAll('[data-testid="cart-item"]')).toHaveLength(2)
    await wrapper.findAll('button').find((b) => b.text() === '削除')!.trigger('click')
    expect(wrapper.findAll('[data-testid="cart-item"]')).toHaveLength(1)
    expect(text(wrapper, 'cart-item-name')).toBe('キャンバストート')
    expect(text(wrapper, 'cart-subtotal')).toContain('5,500 円')
    expect(text(wrapper, 'cart-shipping')).toContain('0 円')
  })

  it('AC-0002-13 商品合計は、小計の合計', async () => {
    const { wrapper, router } = await open('/products/socks-3p?now=2026-11-27T12:00')
    await addFromProductPage(wrapper, 'FREE', '2')
    await router.push('/products/canvas-tote?now=2026-11-27T12:00')
    await flushPromises()
    await addFromProductPage(wrapper, 'FREE', '1')
    await router.push('/cart?now=2026-11-27T12:00')
    await flushPromises()
    const subs = wrapper.findAll('[data-testid="cart-item-subtotal"]').map((e) => e.text())
    expect(subs[0]).toContain('2,640 円')
    expect(subs[1]).toContain('5,500 円')
    expect(text(wrapper, 'cart-subtotal')).toContain('8,140 円')
    expect(text(wrapper, 'cart-total')).toContain('8,140 円')
  })
})
