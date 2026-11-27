import { describe, it, expect } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import App from '../../app/App.vue'
import { buildMemoryRouter } from '../../app/router'

async function open(path: string) {
  const router = buildMemoryRouter()
  router.push(path)
  await router.isReady()
  const wrapper = mount(App, { global: { plugins: [router] } })
  await flushPromises()
  return { wrapper, router }
}

describe('FEAT-0001 画面', () => {
  it('AC-0001-01 一覧と商品の画面に「8,580 円（税込）」の書き方で出る', async () => {
    const { wrapper, router } = await open('/?now=2026-11-27T12:00')
    const cards = wrapper.findAll('[data-testid="product-card"]')
    const shirt = cards.find((c) => c.find('[data-testid="product-name"]').text() === 'オーバーサイズシャツ')!
    expect(shirt.find('[data-testid="product-price"]').text()).toBe('8,580 円（税込）')
    const socks = cards.find((c) => c.find('[data-testid="product-name"]').text() === 'ソックス 3 足組')!
    expect(socks.find('[data-testid="product-price"]').text()).toBe('1,320 円（税込）')
    await router.push('/products/oversize-shirt?now=2026-11-27T12:00')
    await flushPromises()
    expect(wrapper.get('[data-testid="product-price"]').text()).toBe('8,580 円（税込）')
  })

  it('AC-0001-02 セール期間の外のウールキャップは 2,579 円（税込）', async () => {
    const { wrapper } = await open('/?now=2026-11-27T12:00')
    const cap = wrapper
      .findAll('[data-testid="product-card"]')
      .find((c) => c.find('[data-testid="product-name"]').text() === 'ウールキャップ')!
    expect(cap.get('[data-testid="product-price"]').text()).toBe('2,579 円（税込）')
  })

  it('AC-0001-03 セール中の商品の画面は、今の値段と元の値段が出る', async () => {
    const { wrapper } = await open('/products/wool-cap?now=2026-12-10T12:00')
    expect(wrapper.get('[data-testid="product-price"]').text()).toBe('1,980 円（税込）')
    expect(wrapper.get('[data-testid="product-original-price"]').text()).toBe('2,579 円（税込）')
  })

  it('AC-0001-05 セール期間の外では、元の値段は出ない', async () => {
    const { wrapper } = await open('/products/wool-cap?now=2026-12-16T12:00')
    expect(wrapper.find('[data-testid="product-original-price"]').exists()).toBe(false)
    expect(wrapper.get('[data-testid="product-price"]').text()).toBe('2,579 円（税込）')
  })

  it('AC-0001-06 在庫 0 のサイズは選べず、売り切れの知らせは出ない', async () => {
    const { wrapper } = await open('/products/oversize-shirt?now=2026-11-27T12:00')
    const options = wrapper.findAll('[data-testid="size-option"]')
    const bySize = Object.fromEntries(options.map((o) => [o.attributes('data-size'), o.attributes('disabled') !== undefined]))
    expect(bySize).toEqual({ S: false, M: true, L: false })
    expect(wrapper.find('[data-testid="sold-out"]').exists()).toBe(false)
  })

  it('AC-0001-07 どのサイズも 0 なら、選べず、売り切れの知らせが出る', async () => {
    const { wrapper } = await open('/products/leather-sneaker?now=2026-11-27T12:00')
    const options = wrapper.findAll('[data-testid="size-option"]')
    expect(options.length).toBe(2)
    expect(options.every((o) => o.attributes('disabled') !== undefined)).toBe(true)
    expect(wrapper.get('[data-testid="sold-out"]').text()).toContain('売り切れ')
  })

  it('AC-0001-08 セール中は、一覧にもセールの値段が出る', async () => {
    const { wrapper } = await open('/?now=2026-12-10T12:00')
    const cap = wrapper
      .findAll('[data-testid="product-card"]')
      .find((c) => c.find('[data-testid="product-name"]').text() === 'ウールキャップ')!
    expect(cap.get('[data-testid="product-price"]').text()).toBe('1,980 円（税込）')
  })

  it('AC-0001-09 now は画面を移っても引き継がれ、その日時で使われる', async () => {
    const { wrapper, router } = await open('/?now=2026-12-10T12:00')
    await wrapper.findAll('[data-testid="product-card"]')
      .find((c) => c.find('[data-testid="product-name"]').text() === 'ウールキャップ')!
      .trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/products/wool-cap')
    expect(router.currentRoute.value.query.now).toBe('2026-12-10T12:00')
    expect(wrapper.get('[data-testid="product-price"]').text()).toBe('1,980 円（税込）')
    await wrapper.get('[data-testid="nav-home"]').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.query.now).toBe('2026-12-10T12:00')
    // カート画面での今の日時の利用は、FEAT-0002 のテストで確かめる。ここでは URL の now が残ることまで確かめる。
    await router.push('/cart')
    expect(router.currentRoute.value.query.now).toBe('2026-12-10T12:00')
  })
})
