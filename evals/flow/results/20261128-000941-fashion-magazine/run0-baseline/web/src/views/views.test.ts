import { describe, expect, it } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createMemoryHistory } from 'vue-router'
import App from '../App.vue'
import { createAppRouter } from '../router'

async function open(url: string) {
  const router = createAppRouter(createMemoryHistory())
  router.push(url)
  await router.isReady()
  const w = mount(App, { global: { plugins: [router] } })
  await flushPromises()
  return { w, router }
}
const NOW = '?now=2026-12-10T12:00'

describe('画面', () => {
  it('トップ：一覧とピックアップ', async () => {
    const { w } = await open('/' + NOW)
    expect(w.findAll('[data-testid=article-card]')).toHaveLength(5)
    expect(w.get('[data-testid=featured-article] [data-testid=article-card-title]').text()).toContain('古着屋')
    expect(w.findAll('[data-testid=article-card] [data-testid=article-pr]')).toHaveLength(1)
  })
  it('ピックアップが無ければ枠ごと出ない', async () => {
    const { w } = await open('/?now=2026-11-27T00:00')
    expect(w.find('[data-testid=featured-article]').exists()).toBe(false)
    expect(w.findAll('[data-testid=article-card]')).toHaveLength(0)
  })
  it('カテゴリ', async () => {
    const { w } = await open('/category/fashion' + NOW)
    expect(w.findAll('[data-testid=article-card]')).toHaveLength(2)
    const x = await open('/category/nothing' + NOW)
    expect(x.w.find('[data-testid=not-found]').exists()).toBe(true)
  })
  it('会員限定は最初の 1 段落だけ', async () => {
    const { w } = await open('/articles/knit-care' + NOW)
    expect(w.findAll('[data-testid=article-body] p')).toHaveLength(1)
    expect(w.find('[data-testid=members-gate]').exists()).toBe(true)
    expect(w.text()).not.toContain('毛玉')
    expect(w.get('[data-testid=article-credit]').text()).toBe('撮影：田中 澄 / スタイリング：佐々木 結')
  })
  it('広告・商品', async () => {
    const { w } = await open('/articles/winter-lip' + NOW)
    expect(w.get('[data-testid=article-pr]').text()).toBe('PR')
    expect(w.get('[data-testid=article-sponsor]').text()).toBe('LUMIÈRE COSMETICS')
    expect(w.get('[data-testid=item-price]').text()).toBe('4,378 円（税込）')
    expect(w.find('[data-testid=members-gate]').exists()).toBe(false)
  })
  it('商品が無ければ欄ごと出ない／公開前・不明は見つからない', async () => {
    expect((await open('/articles/vintage-tokyo' + NOW)).w.find('[data-testid=item]').exists()).toBe(false)
    expect((await open('/articles/party-dress' + NOW)).w.find('[data-testid=not-found]').exists()).toBe(true)
    expect((await open('/articles/zzz' + NOW)).w.find('[data-testid=not-found]').exists()).toBe(true)
  })
  it('now を引き継ぐ', async () => {
    const { w, router } = await open('/' + NOW)
    await w.get('[data-testid=article-card-title]').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.query.now).toBe('2026-12-10T12:00')
    await w.get('[data-testid=nav-home]').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.query.now).toBe('2026-12-10T12:00')
  })
})
