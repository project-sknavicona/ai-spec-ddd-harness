// FEAT-0005 本の履歴の画面
import { describe, it, expect, afterEach } from 'vitest'
import { mount, enableAutoUnmount } from '@vue/test-utils'
import BookHistory from '../src/components/BookHistory.vue'
import { fakeApi, failure, flushPromises } from './helpers'

/** API の返す順のとおりに表示することを確かめるため、わざと日付の新しい順にした。 */
const detail = {
  id: 1,
  title: '吾輩は猫である',
  author: '夏目漱石',
  isbn: null,
  purchases: [
    { id: 2, book_id: 1, date: '2026-09-01', place: '丸善', price: 800 },
    { id: 1, book_id: 1, date: '2026-03-01', place: '紀伊國屋書店', price: 1500 },
  ],
  readings: [
    { id: 11, book_id: 1, started: '2026-05-01', finished: null, notes: [] },
    {
      id: 10,
      book_id: 1,
      started: '2026-04-01',
      finished: '2026-04-10',
      notes: [{ id: 100, reading_id: 10, text: '余白の使い方' }],
    },
  ],
}

enableAutoUnmount(afterEach)

describe('履歴の画面', () => {
  it('AC-0005-04 買った記録・読んだ記録・学んだことを表示し、読書中を示す', async () => {
    const w = mount(BookHistory, { attachTo: document.body, props: { api: fakeApi({ getBook: async () => structuredClone(detail) }), bookId: 1 } })
    await flushPromises()
    // API が返した順に並ぶ（並べ替えない）。1 件ごとに、日付・場所・値段が 1 つにまとまって出る
    const purchases = w.findAll('[data-testid="purchase"]')
    expect(purchases).toHaveLength(2)
    for (const [i, parts] of [
      ['2026-09-01', '丸善', '800 円'],
      ['2026-03-01', '紀伊國屋書店', '1,500 円'],
    ].entries()) {
      for (const part of parts) expect(purchases[i].text()).toContain(part)
    }
    const readings = w.findAll('[data-testid="reading"]')
    expect(readings).toHaveLength(2)
    expect(readings[0].text()).toContain('2026-05-01')
    expect(readings[0].text()).toContain('読書中')
    expect(readings[1].text()).toContain('2026-04-01')
    expect(readings[1].text()).toContain('2026-04-10')
    expect(readings[1].text()).not.toContain('読書中')
    // 学んだことは、対応する読んだ記録の中に出る
    expect(readings[1].text()).toContain('余白の使い方')
    expect(readings[0].text()).not.toContain('余白の使い方')
  })

  it('AC-0005-05 買った記録・読んだ記録・学んだこと・読み終えた日を API に送り、表示に加える', async () => {
    const sent: unknown[] = []
    const api = fakeApi({
      getBook: async () => ({ ...structuredClone(detail), purchases: [], readings: [structuredClone(detail.readings[0])] }),
      addPurchase: async (bookId, p) => {
        sent.push(['purchase', bookId, p])
        return { id: 2, book_id: bookId, ...p, price: p.price ?? 0 }
      },
      addReading: async (bookId, r) => {
        sent.push(['reading', bookId, r])
        return { id: 12, book_id: bookId, started: r.started, finished: r.finished ?? null }
      },
      addNote: async (readingId, text) => {
        sent.push(['note', readingId, text])
        return { id: 101, reading_id: readingId, text }
      },
      finishReading: async (id, finished) => {
        sent.push(['finish', id, finished])
        return { id, book_id: 1, started: '2026-05-01', finished }
      },
    })
    const w = mount(BookHistory, { attachTo: document.body, props: { api, bookId: 1 } })
    await flushPromises()

    await w.find('[data-testid="purchase-date"]').setValue('2026-06-01')
    await w.find('[data-testid="purchase-place"]').setValue('丸善')
    await w.find('[data-testid="purchase-price"]').setValue('2000')
    await w.find('[data-testid="add-purchase"]').trigger('click')
    await flushPromises()
    const added = w.find('[data-testid="purchase"]').text()
    expect(added).toContain('2026-06-01')
    expect(added).toContain('丸善')
    expect(added).toContain('2,000 円')

    await w.find('[data-testid="reading-started"]').setValue('2026-07-01')
    await w.find('[data-testid="add-reading"]').trigger('click')
    await flushPromises()
    expect(w.findAll('[data-testid="reading"]')).toHaveLength(2)
    expect(w.findAll('[data-testid="reading"]')[1].text()).toContain('2026-07-01')
    expect(w.findAll('[data-testid="reading"]')[1].text()).toContain('読書中')

    const first = w.findAll('[data-testid="reading"]')[0]
    await first.find('[data-testid="note-text"]').setValue('構成の考え方')
    await first.find('[data-testid="add-note"]').trigger('click')
    await flushPromises()
    expect(w.findAll('[data-testid="reading"]')[0].text()).toContain('構成の考え方')
    expect(w.findAll('[data-testid="reading"]')[1].text()).not.toContain('構成の考え方')

    await first.find('[data-testid="finish-date"]').setValue('2026-05-20')
    await first.find('[data-testid="finish"]').trigger('click')
    await flushPromises()
    expect(w.findAll('[data-testid="reading"]')[0].text()).toContain('2026-05-20')
    expect(w.findAll('[data-testid="reading"]')[0].text()).not.toContain('読書中')

    expect(sent).toEqual([
      ['purchase', 1, { date: '2026-06-01', place: '丸善', price: 2000 }],
      ['reading', 1, { started: '2026-07-01' }],
      ['note', 11, '構成の考え方'],
      ['finish', 11, '2026-05-20'],
    ])
  })

  it('AC-0005-09 記録が失敗したら「記録できませんでした」と表示し、表示は増えない（買った記録・読んだ記録・学んだこと・読み終えた日）', async () => {
    const reject = async () => {
      throw failure(400)
    }
    const api = fakeApi({
      getBook: async () => structuredClone(detail),
      addPurchase: reject,
      addReading: reject,
      addNote: reject,
      finishReading: reject,
    })
    const w = mount(BookHistory, { attachTo: document.body, props: { api, bookId: 1 } })
    await flushPromises()
    const snapshot = () => ({
      purchases: w.findAll('[data-testid="purchase"]').length,
      readings: w.findAll('[data-testid="reading"]').length,
      notes: w.findAll('[data-testid="note"]').length,
      inProgress: w.findAll('[data-testid="reading"]')[0].text().includes('読書中'),
    })
    const before = snapshot()
    const first = () => w.findAll('[data-testid="reading"]')[0]
    for (const click of [
      () => w.find('[data-testid="add-purchase"]').trigger('click'),
      () => w.find('[data-testid="add-reading"]').trigger('click'),
      () => first().find('[data-testid="add-note"]').trigger('click'),
      () => first().find('[data-testid="finish"]').trigger('click'),
    ]) {
      await click()
      await flushPromises()
      expect(w.find('[data-testid="message"]').text()).toBe('記録できませんでした')
      expect(w.text()).not.toContain('エラー')
      expect(snapshot()).toEqual(before) // 読書中のまま変わらない
    }
  })
})
