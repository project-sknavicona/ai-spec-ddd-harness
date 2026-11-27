import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import BookDetailView from './BookDetailView.vue'
import * as api from './api'
import { ApiError } from './errors'

vi.mock('./api')

const base = { id: 7, title: '吾輩は猫である', author: '夏目漱石', isbn: '' }
const detail = (over: Partial<api.BookDetail> = {}): api.BookDetail => ({ ...base, purchases: [], readings: [], ...over })

const full = detail({
  purchases: [
    { id: 1, book_id: 7, date: '2025-12-31', place: '古本市', price: 300 },
    { id: 2, book_id: 7, date: '2026-03-10', place: '駅前書店', price: 1500 },
  ],
  readings: [
    {
      id: 11, book_id: 7, started: '2026-01-01', finished: '2026-01-20', notes: [],
    },
    {
      id: 12, book_id: 7, started: '2026-04-01', finished: null,
      notes: [
        { id: 21, reading_id: 12, text: '構造を先に決める' },
        { id: 22, reading_id: 12, text: '理由を書く' },
      ],
    },
  ],
})

// form の submit は、document に付いていないと jsdom で起きないので、付けて、終わったら外す。
afterEach(() => {
  document.body.innerHTML = ''
})

beforeEach(() => {
  vi.resetAllMocks()
})

async function show(first: api.BookDetail, ...next: api.BookDetail[]) {
  const get = vi.mocked(api.getBook).mockResolvedValueOnce(first)
  next.forEach((d) => get.mockResolvedValueOnce(d))
  const w = mount(BookDetailView, { props: { bookId: 7 }, attachTo: document.body })
  await flushPromises()
  return w
}

const input = (w: ReturnType<typeof mount>, id: string) => w.get(`[data-testid="${id}"]`)

describe('本の画面', () => {
  it('AC-0005-03: 買った記録・読んだ記録・学んだことを、API が返した順に表示する', async () => {
    const w = await show(full)
    const text = w.text()
    expect(text).toContain('吾輩は猫である')
    expect(text).toContain('駅前書店')
    expect(text).toContain('1,500円')
    expect(text).toContain('300円')
    expect(text.indexOf('古本市')).toBeLessThan(text.indexOf('駅前書店'))
    expect(text).toContain('2026-01-20')
    expect(text.indexOf('2026-01-01')).toBeLessThan(text.indexOf('2026-04-01'))
    expect(text.indexOf('構造を先に決める')).toBeLessThan(text.indexOf('理由を書く'))
  })

  it('AC-0005-03: 画面は並べ替えない（API が不揃いの順で返しても、その順のまま表示する）', async () => {
    const w = await show(
      detail({
        purchases: [
          { id: 2, book_id: 7, date: '2026-03-10', place: '後の店', price: 1500 },
          { id: 1, book_id: 7, date: '2025-12-31', place: '前の店', price: 300 },
        ],
        readings: [
          {
            id: 12, book_id: 7, started: '2026-04-01', finished: null,
            notes: [
              { id: 22, reading_id: 12, text: 'ん：後に付けた' },
              { id: 21, reading_id: 12, text: 'あ：先に付けた' },
            ],
          },
          { id: 11, book_id: 7, started: '2026-01-01', finished: '2026-01-20', notes: [] },
        ],
      }),
    )
    const text = w.text()
    expect(text.indexOf('後の店')).toBeLessThan(text.indexOf('前の店'))
    expect(text).toContain('2026-03-10')
    expect(text).toContain('2025-12-31')
    expect(text.indexOf('2026-04-01')).toBeLessThan(text.indexOf('2026-01-01'))
    expect(text.indexOf('ん：後に付けた')).toBeLessThan(text.indexOf('あ：先に付けた'))
  })

  it('AC-0005-03: 読み終えていない読んだ記録は「読書中」と表示する', async () => {
    const w = await show(full)
    const readings = w.findAll('[data-testid="reading"]')
    expect(readings).toHaveLength(2)
    expect(readings[0].text()).not.toContain('読書中')
    expect(readings[1].text()).toContain('読書中')
  })

  it('AC-0005-04: 買った記録を入れて押すと、API が正しい内容で呼ばれ、表示に反映される', async () => {
    const after = detail({ purchases: [{ id: 3, book_id: 7, date: '2026-05-01', place: '通販', price: 2000 }] })
    const w = await show(detail(), after)
    vi.mocked(api.addPurchase).mockResolvedValue(after.purchases[0])
    await input(w, 'purchase-date').setValue('2026-05-01')
    await input(w, 'purchase-place').setValue('通販')
    await input(w, 'purchase-price').setValue('2000')
    await input(w, 'purchase-submit').trigger('click')
    await flushPromises()
    expect(api.addPurchase).toHaveBeenCalledWith(7, { date: '2026-05-01', place: '通販', price: 2000 })
    expect(w.text()).toContain('通販')
    expect(w.text()).toContain('2,000円')
  })

  it('AC-0005-04: 読んだ記録を入れて押すと、API が正しい内容で呼ばれ、表示に反映される', async () => {
    const created = { id: 5, book_id: 7, started: '2026-06-01', finished: null, notes: [] }
    const w = await show(detail(), detail({ readings: [created] }))
    vi.mocked(api.addReading).mockResolvedValue(created)
    await input(w, 'reading-started').setValue('2026-06-01')
    await input(w, 'reading-submit').trigger('click')
    await flushPromises()
    expect(api.addReading).toHaveBeenCalledWith(7, { started: '2026-06-01' })
    expect(w.text()).toContain('2026-06-01')
    expect(w.text()).toContain('読書中')
  })

  it('AC-0005-04: 学んだことを入れて押すと、API が正しい内容で呼ばれ、表示に反映される', async () => {
    const reading = { id: 12, book_id: 7, started: '2026-04-01', finished: null, notes: [] }
    const note = { id: 30, reading_id: 12, text: '設計の理由を残す' }
    const w = await show(detail({ readings: [reading] }), detail({ readings: [{ ...reading, notes: [note] }] }))
    vi.mocked(api.addNote).mockResolvedValue(note)
    await input(w, 'note-text-12').setValue('設計の理由を残す')
    await input(w, 'note-submit-12').trigger('click')
    await flushPromises()
    expect(api.addNote).toHaveBeenCalledWith(12, '設計の理由を残す')
    expect(w.text()).toContain('設計の理由を残す')
  })

  it('AC-0005-04: 読み終えていない記録に読み終えた日を入れて押すと、API の PATCH が呼ばれ、表示に反映される', async () => {
    const reading = { id: 12, book_id: 7, started: '2026-04-01', finished: null, notes: [] }
    const done = { ...reading, finished: '2026-04-20' }
    const w = await show(detail({ readings: [reading] }), detail({ readings: [done] }))
    vi.mocked(api.finishReading).mockResolvedValue(done)
    await input(w, 'finish-date-12').setValue('2026-04-20')
    await input(w, 'finish-submit-12').trigger('click')
    await flushPromises()
    expect(api.finishReading).toHaveBeenCalledWith(12, '2026-04-20')
    expect(w.text()).toContain('2026-04-20')
    expect(w.text()).not.toContain('読書中')
  })

  it('AC-0005-04: 買った場所を空にして押し、API が 400 を返すと、画面は検査せずに API を呼び、「入力を確かめてください」と表示し、入力欄の値を残す', async () => {
    const w = await show(detail())
    vi.mocked(api.addPurchase).mockRejectedValue(new ApiError(400))
    await input(w, 'purchase-date').setValue('2026-05-01')
    await input(w, 'purchase-price').setValue('2000')
    await input(w, 'purchase-submit').trigger('click')
    await flushPromises()
    expect(api.addPurchase).toHaveBeenCalledWith(7, { date: '2026-05-01', place: '', price: 2000 })
    expect(w.text()).toContain('入力を確かめてください')
    expect((input(w, 'purchase-date').element as HTMLInputElement).value).toBe('2026-05-01')
    expect((input(w, 'purchase-price').element as HTMLInputElement).value).toBe('2000')
  })

  it('AC-0005-07: 記録は済んだが、表示の読み直しに失敗したときは、記録したことと、開き直すことを表示し、入力欄を空にする', async () => {
    const w = await show(detail())
    vi.mocked(api.addPurchase).mockResolvedValue({ id: 3, book_id: 7, date: '2026-05-01', place: '通販', price: 2000 })
    vi.mocked(api.getBook).mockRejectedValue(new TypeError('Failed to fetch'))
    await input(w, 'purchase-date').setValue('2026-05-01')
    await input(w, 'purchase-place').setValue('通販')
    await input(w, 'purchase-price').setValue('2000')
    await input(w, 'purchase-submit').trigger('click')
    await flushPromises()
    expect(w.text()).toContain('記録しました。表示を更新できませんでした。画面を開き直してください')
    expect(w.text()).not.toContain('通信に失敗しました')
    expect((input(w, 'purchase-place').element as HTMLInputElement).value).toBe('')
  })

  it('AC-0005-08: 「読み終えた日を入れる」操作は、読み終えていない記録にだけある', async () => {
    const w = await show(full)
    expect(w.find('[data-testid="finish-submit-12"]').exists()).toBe(true)
    expect(w.find('[data-testid="finish-submit-11"]').exists()).toBe(false)
    expect(w.find('[data-testid="finish-date-11"]').exists()).toBe(false)
  })

  it('AC-0005-07: API が 500 を返すと、表示と入力欄の値は直前のままで、「通信に失敗しました。もう一度お試しください」と表示する', async () => {
    const w = await show(full)
    vi.mocked(api.addNote).mockRejectedValue(new ApiError(500))
    await input(w, 'note-text-12').setValue('書きかけ')
    await input(w, 'note-submit-12').trigger('click')
    await flushPromises()
    expect(w.text()).toContain('通信に失敗しました。もう一度お試しください')
    expect(w.text()).toContain('構造を先に決める')
    expect((input(w, 'note-text-12').element as HTMLInputElement).value).toBe('書きかけ')
  })

  it('AC-0005-04: 買った金額の欄が空白だけのときは、0 円にせず、金額なしで API に送る', async () => {
    const w = await show(detail())
    vi.mocked(api.addPurchase).mockRejectedValue(new ApiError(400))
    await input(w, 'purchase-price').setValue('   ')
    await input(w, 'purchase-submit').trigger('click')
    await flushPromises()
    expect(api.addPurchase).toHaveBeenCalledWith(7, { date: '', place: '', price: null })
  })

  it.each([
    ['買った記録', 'purchase-submit', () => vi.mocked(api.addPurchase)],
    ['読んだ記録', 'reading-submit', () => vi.mocked(api.addReading)],
  ])('AC-0005-07: %s の追加で API が 500・404・切断のいずれでも、表示は直前のままで、同じ文言を表示する', async (_name, submit, mockOf) => {
    for (const failure of [new ApiError(500), new ApiError(404), new TypeError('Failed to fetch')]) {
      const w = await show(full)
      mockOf().mockRejectedValue(failure)
      await input(w, submit).trigger('click')
      await flushPromises()
      expect(w.text()).toContain('通信に失敗しました。もう一度お試しください')
      expect(w.text()).toContain('駅前書店')
      w.unmount()
      vi.mocked(api.getBook).mockReset()
    }
  })

  it('AC-0005-07: 読み終えた日を入れる操作で API が 500 を返すと、記録は読書中のままで、同じ文言を表示する', async () => {
    const w = await show(full)
    vi.mocked(api.finishReading).mockRejectedValue(new ApiError(500))
    await input(w, 'finish-date-12').setValue('2026-05-01')
    await input(w, 'finish-submit-12').trigger('click')
    await flushPromises()
    expect(w.text()).toContain('通信に失敗しました。もう一度お試しください')
    expect(w.findAll('[data-testid="reading"]')[1].text()).toContain('読書中')
    expect((input(w, 'finish-date-12').element as HTMLInputElement).value).toBe('2026-05-01')
  })

  it('AC-0005-07: 本の画面を開いたときに API につながらないと、同じ文言を表示する', async () => {
    vi.mocked(api.getBook).mockRejectedValue(new TypeError('Failed to fetch'))
    const w = mount(BookDetailView, { props: { bookId: 7 }, attachTo: document.body })
    await flushPromises()
    expect(w.text()).toContain('通信に失敗しました。もう一度お試しください')
  })
})
