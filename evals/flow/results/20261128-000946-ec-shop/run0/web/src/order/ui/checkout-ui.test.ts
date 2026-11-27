import { describe, it, expect, beforeEach } from 'vitest'
import { mount, flushPromises, type VueWrapper } from '@vue/test-utils'
import App from '../../app/App.vue'
import { buildMemoryRouter } from '../../app/router'
import { clearCart } from '../../cart/application/cartStore'

async function open(path: string) {
  const router = buildMemoryRouter()
  router.push(path)
  await router.isReady()
  const wrapper = mount(App, { global: { plugins: [router] } })
  await flushPromises()
  return { wrapper, router }
}

const text = (w: VueWrapper, id: string) => w.get(`[data-testid="${id}"]`).text()

async function putInCart(w: VueWrapper, size: string, qty: string) {
  await w.get(`[data-testid="size-option"][data-size="${size}"]`).trigger('click')
  await w.get('[data-testid="quantity"]').setValue(qty)
  await w.get('form').trigger('submit')
  await flushPromises()
}

async function fill(w: VueWrapper, v: Partial<Record<'name' | 'postal' | 'address' | 'email', string>>) {
  const all = { name: '山田 太郎', postal: '150-0001', address: '東京都渋谷区神宮前 1-1-1', email: 'taro@example.com', ...v }
  for (const [key, value] of Object.entries(all)) await w.get(`[data-testid="checkout-${key}"]`).setValue(value)
}

async function submit(w: VueWrapper) {
  await w.get('form').trigger('submit')
  await flushPromises()
}

beforeEach(() => {
  sessionStorage.clear()
  clearCart()
})

describe('FEAT-0003 注文（画面）', () => {
  it('AC-0003-01 入力が空の項目は、名前と「入力してください」を含む知らせが出る', async () => {
    const { wrapper, router } = await open('/products/socks-3p?now=2026-11-27T12:00')
    await putInCart(wrapper, 'FREE', '1')
    await router.push('/checkout?now=2026-11-27T12:00')
    await flushPromises()
    await fill(wrapper, { postal: '' })
    await submit(wrapper)
    expect(text(wrapper, 'error-message')).toContain('郵便番号')
    expect(text(wrapper, 'error-message')).toContain('入力してください')
    expect(wrapper.find('[data-testid="order-done"]').exists()).toBe(false)
  })

  it('AC-0003-02 郵便番号の誤りは、「7 桁の半角の数字」を含む知らせが出て、入力は消えない', async () => {
    const { wrapper, router } = await open('/products/socks-3p?now=2026-11-27T12:00')
    await putInCart(wrapper, 'FREE', '1')
    await router.push('/checkout?now=2026-11-27T12:00')
    await flushPromises()
    await fill(wrapper, { postal: '15-00001' })
    await submit(wrapper)
    expect(text(wrapper, 'error-message')).toContain('7 桁の半角の数字')
    expect((wrapper.get('[data-testid="checkout-name"]').element as HTMLInputElement).value).toBe('山田 太郎')
  })

  it('AC-0003-05 受け付けると、「ご注文を受け付けました」とお支払い合計（送料込み）が出る', async () => {
    const { wrapper, router } = await open('/products/socks-3p?now=2026-11-27T12:00')
    await putInCart(wrapper, 'FREE', '1')
    await wrapper.get('[data-testid="nav-cart"]').trigger('click')
    await flushPromises()
    expect(text(wrapper, 'cart-total')).toContain('1,870 円')
    await wrapper.get('[data-testid="checkout-link"]').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/checkout')
    await fill(wrapper, {})
    await submit(wrapper)
    expect(text(wrapper, 'order-done')).toContain('ご注文を受け付けました')
    expect(text(wrapper, 'order-total')).toBe('1,870 円（税込）')
    expect(wrapper.find('[data-testid="error-message"]').exists()).toBe(false)
    // 注文は保存しない（受け付けても、保存先には何も書かれない）
    expect(localStorage.length).toBe(0)
    expect(sessionStorage.getItem('orbit-supply-cart')).toBe('[]')
  })

  it('AC-0003-06 空のカートで注文の URL を開いても、受け付けない', async () => {
    const { wrapper } = await open('/checkout?now=2026-11-27T12:00')
    await fill(wrapper, {})
    await submit(wrapper)
    expect(text(wrapper, 'error-message')).toContain('カートに商品がありません')
    expect(wrapper.find('[data-testid="order-done"]').exists()).toBe(false)
  })

  it('AC-0003-07 カートで見せていた額で受け付ける（開き直さずに、セールが終わっても）', async () => {
    const { wrapper, router } = await open('/products/wool-cap?now=2026-12-15T23:59')
    await putInCart(wrapper, 'FREE', '1')
    await router.push('/cart?now=2026-12-15T23:59')
    await flushPromises()
    expect(text(wrapper, 'cart-total')).toContain('2,530 円')
    await router.push('/checkout?now=2026-12-16T00:00')
    await flushPromises()
    await fill(wrapper, {})
    await submit(wrapper)
    expect(text(wrapper, 'order-total')).toBe('2,530 円（税込）')
    // 明細の金額は、見出しの合計と食い違うときは出さない（セール終了後の価格を混ぜない）
    expect(wrapper.find('.receipt').text()).not.toContain('2,579')
  })

  it('AC-0003-08 受け付けたあとは、カートが空になる', async () => {
    const { wrapper, router } = await open('/products/socks-3p?now=2026-11-27T12:00')
    await putInCart(wrapper, 'FREE', '1')
    await router.push('/checkout?now=2026-11-27T12:00')
    await flushPromises()
    await fill(wrapper, {})
    await submit(wrapper)
    expect(wrapper.find('[data-testid="order-done"]').exists()).toBe(true)
    await router.push('/cart?now=2026-11-27T12:00')
    await flushPromises()
    expect(wrapper.findAll('[data-testid="cart-item"]')).toHaveLength(0)
    expect(text(wrapper, 'cart-shipping')).toBe('0 円（税込）')
    expect(text(wrapper, 'cart-total')).toBe('0 円（税込）')
  })
})
