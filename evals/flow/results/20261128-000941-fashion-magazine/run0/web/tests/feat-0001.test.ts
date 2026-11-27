import { describe, it, expect, vi, afterEach } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import { open, make, ids, NOW } from './helpers'
import { resolveNow } from '../src/domain/now'


describe('FEAT-0001 新しい記事を見つける', () => {
  afterEach(() => { vi.useRealTimers() })

  // AC-0001-01
  it('AC-0001-01 公開済みの記事を新しい順に出し、公開前は出さない', async () => {
    const { wrapper } = await open(`/?now=${NOW}`)
    expect(ids(wrapper)).toEqual([
      'ブーツの選び方、はじめの一足',
      '冬の唇に、深いボルドーを',
      'ニットの手入れ、3 つの基本',
      '冬のコートは、丈で選ぶ',
      '東京の古着屋めぐり',
    ])
  })

  // AC-0001-02
  it('AC-0001-02 公開日時の 1 分前は出ない', async () => {
    const { wrapper } = await open('/?now=2026-12-10T11:59')
    expect(ids(wrapper)).not.toContain('ブーツの選び方、はじめの一足')
    const at = await open('/?now=2026-12-10T12:00')
    expect(ids(at.wrapper)).toContain('ブーツの選び方、はじめの一足')
  })

  // AC-0001-03
  it('AC-0001-03 同じ公開日時なら id の昇順', async () => {
    const arts = [make({ id: 'a-y' }), make({ id: 'a-x' })]
    const { wrapper } = await open(`/?now=${NOW}`, arts)
    expect(ids(wrapper)).toEqual(['a-x', 'a-y'])
  })

  // AC-0001-04
  it('AC-0001-04 ピックアップに featured の記事を出し、一覧にも重ねる', async () => {
    const arts = [make({ id: 'plain' }), make({ id: 'vintage', featured: true, published_at: '2026-11-28T07:00' })]
    const { wrapper } = await open(`/?now=${NOW}`, arts)
    const f = wrapper.find('[data-testid="featured-article"]')
    expect(f.find('[data-testid="article-card-title"]').text()).toBe('vintage')
    expect(ids(wrapper)).toContain('vintage')
  })

  // AC-0001-05
  it('AC-0001-05 公開済みの記事が無ければ、ピックアップも一覧も出ない', async () => {
    const arts = [make({ id: 'vintage', featured: true, published_at: '2026-11-28T07:00' })]
    const { wrapper } = await open('/?now=2026-11-27T12:00', arts)
    expect(wrapper.find('[data-testid="featured-article"]').exists()).toBe(false)
    expect(ids(wrapper)).toEqual([])
  })

  // AC-0001-06
  it('AC-0001-06 カテゴリの一覧は、そのカテゴリの公開済みの記事だけ', async () => {
    const { wrapper } = await open(`/category/fashion?now=${NOW}`)
    expect(ids(wrapper)).toEqual(['ブーツの選び方、はじめの一足', '冬のコートは、丈で選ぶ'])
  })

  // AC-0001-07
  it('AC-0001-07 3 つ以外のカテゴリは見つかりません', async () => {
    const { wrapper } = await open(`/category/travel?now=${NOW}`)
    expect(wrapper.find('[data-testid="not-found"]').exists()).toBe(true)
  })

  // AC-0001-08
  it('AC-0001-08 公開前の記事は見つかりません', async () => {
    const { wrapper } = await open(`/articles/party-dress?now=${NOW}`)
    expect(wrapper.find('[data-testid="not-found"]').exists()).toBe(true)
    expect(wrapper.find('[data-testid="article-title"]').exists()).toBe(false)
  })

  // AC-0001-09
  it('AC-0001-09 存在しない記事は見つかりません', async () => {
    const { wrapper } = await open(`/articles/no-such-article?now=${NOW}`)
    expect(wrapper.find('[data-testid="not-found"]').exists()).toBe(true)
  })

  // AC-0001-10
  it('AC-0001-10 画面を移っても ?now= を引き継ぎ、移った先も同じ日時で決まる', async () => {
    const { wrapper, router } = await open(`/?now=${NOW}`)
    await wrapper.find('[data-testid="article-card-title"]').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.query.now).toBe(NOW)
    expect(wrapper.find('[data-testid="article-title"]').exists()).toBe(true) // 公開日時ちょうどの記事が開ける
    expect(wrapper.find('[data-testid="not-found"]').exists()).toBe(false)
    const beauty = wrapper.findAll('.categories a').find((a) => a.attributes('href')?.includes('/category/beauty'))!
    await beauty.trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.query.now).toBe(NOW)
    expect(ids(wrapper)).toEqual(['冬の唇に、深いボルドーを'])
  })

  // AC-0001-11
  it('AC-0001-11 形式の合わない ?now= は無視して現在の日本時間を使う', async () => {
    vi.useFakeTimers({ toFake: ['Date'] })
    vi.setSystemTime(new Date('2026-12-10T03:00:00Z')) // 日本時間 12:00
    const { wrapper } = await open('/?now=abc')
    expect(ids(wrapper)).toContain('ブーツの選び方、はじめの一足')
    expect(ids(wrapper)).not.toContain('年末のパーティーに、何を着る？')
    expect(resolveNow('2026-13-40T99:99')).toBe('2026-12-10T12:00')
  })

  // AC-0001-12
  it('AC-0001-12 featured が複数なら最新の 1 件', async () => {
    const arts = [
      make({ id: 'old', featured: true, published_at: '2026-12-01T07:00' }),
      make({ id: 'new', featured: true, published_at: '2026-12-05T07:00' }),
    ]
    const { wrapper } = await open(`/?now=${NOW}`, arts)
    expect(wrapper.find('[data-testid="featured-article"] [data-testid="article-card-title"]').text()).toBe('new')
  })

  // AC-0001-13
  it('AC-0001-13 公開日時が同じ featured は id の昇順の先頭', async () => {
    const arts = [
      make({ id: 'f-b', featured: true, published_at: '2026-12-05T07:00' }),
      make({ id: 'f-a', featured: true, published_at: '2026-12-05T07:00' }),
    ]
    const { wrapper } = await open(`/?now=${NOW}`, arts)
    expect(wrapper.find('[data-testid="featured-article"] [data-testid="article-card-title"]').text()).toBe('f-a')
  })

  // AC-0001-14
  it('AC-0001-14 featured が公開前なら枠を出さず、一覧だけを出す', async () => {
    const { wrapper } = await open(`/?now=${NOW}`, [
      make({ id: 'soon', featured: true, published_at: '2026-12-20T07:00' }),
      make({ id: 'now' }),
    ])
    expect(wrapper.find('[data-testid="featured-article"]').exists()).toBe(false)
    expect(ids(wrapper)).toEqual(['now'])
  })

  // AC-0001-15
  it('AC-0001-15 公開済みが無いカテゴリは、見つかりませんではなく案内を出す', async () => {
    const { wrapper } = await open('/category/beauty?now=2026-11-27T12:00')
    expect(wrapper.find('[data-testid="not-found"]').exists()).toBe(false)
    expect(wrapper.text()).toContain('このカテゴリの記事は、まだありません')
    expect(ids(wrapper)).toEqual([])
  })

  // AC-0001-16
  it('AC-0001-16 公開済みが無いトップは案内を出す', async () => {
    const { wrapper } = await open('/?now=2026-11-27T12:00')
    expect(wrapper.find('[data-testid="not-found"]').exists()).toBe(false)
    expect(wrapper.text()).toContain('記事は、まだありません')
  })

  // AC-0001-17
  it('AC-0001-17 nav-home でも ?now= を引き継ぐ', async () => {
    const { wrapper, router } = await open(`/articles/coat-length?now=${NOW}`)
    await wrapper.find('[data-testid="nav-home"]').trigger('click')
    await flushPromises()
    expect(router.currentRoute.value.path).toBe('/')
    expect(router.currentRoute.value.query.now).toBe(NOW)
  })

  // AC-0001-18
  it('AC-0001-18 ?now= が無ければ現在の日本時間で決める', async () => {
    vi.useFakeTimers({ toFake: ['Date'] })
    vi.setSystemTime(new Date('2026-12-10T03:00:00Z'))
    const { wrapper } = await open('/')
    expect(ids(wrapper)).toContain('ブーツの選び方、はじめの一足')
    vi.setSystemTime(new Date('2026-12-10T02:59:00Z'))
    const before = await open('/')
    expect(ids(before.wrapper)).not.toContain('ブーツの選び方、はじめの一足')
  })
})
