import { describe, it, expect } from 'vitest'
import { open, make, ids, NOW } from './helpers'
import { toPrice, formatPrice } from '../src/domain/price'


describe('FEAT-0002 記事を、決まりを守って読む', () => {
  // AC-0002-01
  it('AC-0002-01 会員限定の記事は、リード文と最初の 1 段落だけ見せ、続きを案内する', async () => {
    const { wrapper } = await open(`/articles/knit-care?now=${NOW}`)
    const paragraphs = wrapper.findAll('[data-testid="article-body"] p')
    expect(paragraphs).toHaveLength(1)
    expect(paragraphs[0].text()).toContain('一つ目は')
    expect(wrapper.text()).not.toContain('二つ目は')
    expect(wrapper.text()).not.toContain('三つ目は')
    expect(wrapper.text()).toContain('ニットを長く着るために')
    expect(wrapper.find('[data-testid="members-gate"]').text()).toContain('会員の方だけがお読みいただけます')
  })

  // AC-0002-02
  it('AC-0002-02 会員限定でない記事は、本文をすべて見せる', async () => {
    const { wrapper } = await open(`/articles/coat-length?now=${NOW}`)
    expect(wrapper.findAll('[data-testid="article-body"] p')).toHaveLength(4)
    expect(wrapper.find('[data-testid="members-gate"]').exists()).toBe(false)
  })

  // AC-0002-03
  it('AC-0002-03 会員限定の記事も一覧に載り、本文の 2 段落目以降は出ない', async () => {
    const { wrapper } = await open(`/?now=${NOW}`)
    expect(ids(wrapper)).toContain('ニットの手入れ、3 つの基本')
    const card = wrapper.findAll('[data-testid="article-card"]').find((c) => c.text().includes('ニットの手入れ'))!
    expect(card.text()).toContain('お気に入りのニットを長く着るために')
    expect(wrapper.text()).not.toContain('二つ目は')
  })

  // AC-0002-04
  it('AC-0002-04 広告の記事は、一覧にも記事の画面にも PR を出し、記事の画面に広告主を出す', async () => {
    const list = await open(`/category/beauty?now=${NOW}`)
    const card = list.wrapper.findAll('[data-testid="article-card"]').find((c) => c.text().includes('冬の唇に'))!
    expect(card.find('[data-testid="article-pr"]').text()).toBe('PR')
    const page = await open(`/articles/winter-lip?now=${NOW}`)
    expect(page.wrapper.find('[data-testid="article-pr"]').exists()).toBe(true)
    expect(page.wrapper.find('[data-testid="article-sponsor"]').text()).toContain('LUMIÈRE COSMETICS')
  })

  // AC-0002-05
  it('AC-0002-05 広告でない記事には、印も広告主も出ない', async () => {
    const top = await open(`/?now=${NOW}`)
    const coat = top.wrapper.findAll('[data-testid="article-card"]').find((c) => c.text().includes('冬のコートは'))!
    expect(coat.find('[data-testid="article-pr"]').exists()).toBe(false)
    const page = await open(`/articles/coat-length?now=${NOW}`)
    expect(page.wrapper.find('[data-testid="article-pr"]').exists()).toBe(false)
    expect(page.wrapper.find('[data-testid="article-sponsor"]').exists()).toBe(false)
  })

  // AC-0002-06
  it('AC-0002-06 記事の終わりに、撮影とスタイリングのクレジットを出す', async () => {
    const { wrapper } = await open(`/articles/coat-length?now=${NOW}`)
    const credit = wrapper.find('[data-testid="article-credit"]')
    expect(credit.text()).toContain('撮影：山本 光')
    expect(credit.text()).toContain('スタイリング：佐々木 結')
    const html = wrapper.html()
    expect(html.indexOf('data-testid="article-credit"')).toBeGreaterThan(html.indexOf('data-testid="article-body"'))
  })

  // AC-0002-07
  it('AC-0002-07 値段は税込みで、3 桁ごとにコンマを付けて出す', async () => {
    const { wrapper } = await open(`/articles/coat-length?now=${NOW}`)
    const prices = wrapper.findAll('[data-testid="item"] [data-testid="item-price"]').map((p) => p.text())
    expect(prices).toEqual(['52,800 円（税込）', '2,579 円（税込）'])
    const names = wrapper.findAll('[data-testid="item"] [data-testid="item-name"]').map((p) => p.text())
    expect(names).toEqual(['ウールロングコート', 'レザーグローブ'])
    // 整数で計算する（小数の誤差が出る額を境界として確かめる）
    expect(formatPrice(toPrice(48000))).toBe('52,800 円（税込）')
    expect(toPrice(2345)).toBe(2579)
    expect(toPrice(1)).toBe(1)
    expect(toPrice(9)).toBe(9)
  })

  // AC-0002-08
  it('AC-0002-08 紹介する商品が無い記事には、商品が出ない', async () => {
    const { wrapper } = await open(`/articles/knit-care?now=${NOW}`)
    expect(wrapper.findAll('[data-testid="item"]')).toHaveLength(0)
  })

  // AC-0002-09
  it('AC-0002-09 広告の記事がピックアップでも PR を出す', async () => {
    const arts = [make({ id: 'ad', featured: true, sponsored: true, sponsor: 'X 社' })]
    const { wrapper } = await open(`/?now=${NOW}`, arts)
    expect(wrapper.find('[data-testid="featured-article"] [data-testid="article-pr"]').exists()).toBe(true)
  })

  // AC-0002-10
  it('AC-0002-10 会員限定の記事がピックアップでも、2 段落目以降は出ない', async () => {
    const arts = [make({ id: 'm', featured: true, members_only: true, body: ['最初。', '続きの段落。'] })]
    const { wrapper } = await open(`/?now=${NOW}`, arts)
    const f = wrapper.find('[data-testid="featured-article"]')
    expect(f.exists()).toBe(true)
    expect(f.text()).toContain('m のリード文')
    expect(f.text()).not.toContain('続きの段落')
  })

  // AC-0002-11
  it('AC-0002-11 クレジットが片方だけなら、あるほうだけを出す', async () => {
    const arts = [make({ id: 'half', credits: { photographer: '山本 光' } })]
    const { wrapper } = await open(`/articles/half?now=${NOW}`, arts)
    const credit = wrapper.find('[data-testid="article-credit"]').text()
    expect(credit).toContain('撮影：山本 光')
    expect(credit).not.toContain('スタイリング')
  })
})
