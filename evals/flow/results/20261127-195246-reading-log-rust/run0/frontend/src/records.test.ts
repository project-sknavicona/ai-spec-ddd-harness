import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import { clearError } from './error'
import { hasJapanese } from './api'
import { formatDate, formatYen } from './format'
import { installFakeApi, type FakeServer } from './testing/fakeApi'
import { openScreen, type Screen } from './testing/helpers'

let server: FakeServer
let screen: Screen

async function openBook(): Promise<void> {
  server.books.push({ id: 1, title: '本', author: '著者', isbn: null })
  screen = await openScreen('/books/1')
}

async function addPurchase(date: string, place: string, price: string) {
  await screen.byId('purchase-date').setValue(date)
  await screen.byId('purchase-place').setValue(place)
  await screen.byId('purchase-price').setValue(price)
  await screen.byId('purchase-submit').trigger('submit')
  await flushPromises()
}

async function addReading(started: string, finished = '') {
  await screen.byId('reading-started').setValue(started)
  await screen.byId('reading-finished').setValue(finished)
  await screen.byId('reading-submit').trigger('submit')
  await flushPromises()
}

beforeEach(() => {
  clearError()
  server = installFakeApi()
})

afterEach(() => {
  screen?.wrapper.unmount()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

describe('FEAT-0002 買った記録・読んだ記録・学んだことの画面', () => {
  it('AC-0002-01: 買った記録を入れると、価格が「1,500 円」の書き方で出る', async () => {
    await openBook()
    await addPurchase('2026-03-05', '駅前の書店', '1500')
    const item = screen.allById('purchase-item')
    expect(item).toHaveLength(1)
    expect(item[0].text()).toContain('1,500 円')
    expect(item[0].text()).toContain('駅前の書店')
    expect(formatYen(0)).toBe('0 円')
    expect(formatYen(1234567)).toBe('1,234,567 円')
    await addPurchase('2026-03-06', '', '800')
    expect(screen.allById('purchase-item')).toHaveLength(2)
  })

  it('AC-0002-03: 誤った買った記録は、日本語の知らせを出して加えない', async () => {
    await openBook()
    const cases: [string, string, string][] = [
      ['', '100', '買った日'],
      ['2026-03-05', '-1', '価格'],
      ['2026-03-05', '1.5', '価格'],
      ['2026-03-05', '', '価格'],
    ]
    for (const [date, price, expected] of cases) {
      clearError()
      await addPurchase(date, '', price)
      const message = screen.byId('error-message')
      expect(message.exists(), `${date} ${price}`).toBe(true)
      expect(hasJapanese(message.text())).toBe(true)
      expect(message.text()).toContain(expected)
    }
    expect(screen.allById('purchase-item')).toHaveLength(0)
    await addPurchase('2026-03-05', '', '0')
    expect(screen.byId('error-message').exists()).toBe(false)
    expect(screen.allById('purchase-item')).toHaveLength(1)
  })

  it('AC-0002-06: 読み終えていない記録があるときの 409 の理由を、日本語で出す', async () => {
    await openBook()
    await addReading('2026-03-01')
    expect(screen.allById('reading-item')).toHaveLength(1)
    await addReading('2026-04-01')
    expect(screen.byId('error-message').text()).toContain('読み終えていない')
    expect(screen.allById('reading-item')).toHaveLength(1)
  })

  it('AC-0002-07: 読み終えていない記録の中に、読み終えた日の入力が出て、記録すると消える', async () => {
    await openBook()
    await addReading('2026-03-01')
    expect(screen.byId('reading-finish-date').exists()).toBe(true)
    await screen.byId('reading-finish-date').setValue('2026-02-28')
    await screen.byId('reading-finish-submit').trigger('submit')
    await flushPromises()
    expect(screen.byId('error-message').exists()).toBe(true)
    await screen.byId('reading-finish-date').setValue('2026-03-10')
    await screen.byId('reading-finish-submit').trigger('submit')
    await flushPromises()
    expect(screen.byId('error-message').exists()).toBe(false)
    expect(screen.byId('reading-item').text()).toContain('2026年3月10日')
    expect(screen.byId('reading-finish-date').exists()).toBe(false)
    expect(screen.byId('reading-finish-submit').exists()).toBe(false)
    await addReading('2026-04-01')
    expect(screen.allById('reading-item')).toHaveLength(2)
  })

  it('AC-0002-08: 読んだ記録ごとに学んだことを加えて出し、空は日本語で断る', async () => {
    await openBook()
    await addReading('2026-03-01', '2026-03-02')
    await addReading('2026-04-01')
    const items = screen.allById('reading-item')
    expect(items).toHaveLength(2)
    for (const [i, text] of ['一つ目の学び', '二つ目の学び'].entries()) {
      const item = screen.allById('reading-item')[i]
      await item.find('[data-testid="note-text"]').setValue(text)
      await item.find('[data-testid="note-submit"]').trigger('submit')
      await flushPromises()
    }
    const after = screen.allById('reading-item')
    expect(after[0].findAll('[data-testid="note-item"]').map((n) => n.text())).toEqual(['一つ目の学び'])
    expect(after[1].findAll('[data-testid="note-item"]').map((n) => n.text())).toEqual(['二つ目の学び'])
    await after[1].find('[data-testid="note-text"]').setValue('  ')
    await after[1].find('[data-testid="note-submit"]').trigger('submit')
    await flushPromises()
    expect(screen.byId('error-message').text()).toContain('学んだこと')
  })

  it('AC-0002-09: 記録を消すとき確認を出し、取り消せば残り、承諾すれば消える（学んだことも）', async () => {
    await openBook()
    await addPurchase('2026-03-05', '', '100')
    await addReading('2026-03-01')
    await screen.allById('reading-item')[0].find('[data-testid="note-text"]').setValue('メモ')
    await screen.allById('reading-item')[0].find('[data-testid="note-submit"]').trigger('submit')
    await flushPromises()
    const confirm = vi.spyOn(window, 'confirm')
    confirm.mockReturnValueOnce(false)
    await screen.byId('purchase-delete').trigger('click')
    await flushPromises()
    expect(screen.allById('purchase-item')).toHaveLength(1)
    confirm.mockReturnValueOnce(true)
    await screen.byId('purchase-delete').trigger('click')
    await flushPromises()
    expect(screen.allById('purchase-item')).toHaveLength(0)
    confirm.mockReturnValueOnce(false)
    await screen.byId('reading-delete').trigger('click')
    await flushPromises()
    expect(screen.allById('reading-item')).toHaveLength(1)
    confirm.mockReturnValueOnce(true)
    await screen.byId('reading-delete').trigger('click')
    await flushPromises()
    expect(screen.allById('reading-item')).toHaveLength(0)
    expect(server.notes).toHaveLength(0)
    // 記録の無くなった本は消せる
    confirm.mockReturnValueOnce(true)
    await screen.byId('book-delete').trigger('click')
    await flushPromises()
    expect(server.books).toHaveLength(0)
  })

  it('AC-0002-10: 買った記録・読んだ記録は日付の古い順、学んだことは所属する記録の下に加えた順で出る', async () => {
    await openBook()
    await addPurchase('2026-05-01', '', '1')
    await addPurchase('2026-03-05', '', '2')
    await addReading('2026-06-01', '2026-06-02')
    await addReading('2026-04-01', '2026-04-02')
    await addReading('2026-04-01', '2026-04-03')
    const purchases = screen.allById('purchase-item').map((p) => p.find('.item-title').text())
    expect(purchases).toEqual(['2026年3月5日', '2026年5月1日'])
    // 読み始めた日が同じ 2 件は、加えた順（2026-04-02 まで、2026-04-03 まで）
    const readings = screen.allById('reading-item').map((r) => r.find('.item-title').text())
    expect(readings[0]).toContain('2026年4月1日')
    expect(readings[0]).toContain('2026年4月2日')
    expect(readings[1]).toContain('2026年4月3日')
    expect(readings[2]).toContain('2026年6月1日')
    for (const text of ['一つ目', '二つ目']) {
      const first = screen.allById('reading-item')[0]
      await first.find('[data-testid="note-text"]').setValue(text)
      await first.find('[data-testid="note-submit"]').trigger('submit')
      await flushPromises()
    }
    const notes = screen.allById('reading-item')[0].findAll('[data-testid="note-item"]').map((n) => n.text())
    expect(notes).toEqual(['一つ目', '二つ目'])
    expect(screen.allById('reading-item')[1].findAll('[data-testid="note-item"]')).toHaveLength(0)
  })

  it('AC-0002-11: 記録が無いときは、記録が無いことを日本語の案内で出す', async () => {
    await openBook()
    expect(screen.allById('purchase-item')).toHaveLength(0)
    expect(screen.allById('reading-item')).toHaveLength(0)
    expect(hasJapanese(screen.byId('purchase-empty').text())).toBe(true)
    expect(hasJapanese(screen.byId('reading-empty').text())).toBe(true)
  })

  it('AC-0002-12: 記録の内容を直す入力や、学んだことを直す・消す操作は無い', async () => {
    await openBook()
    await addPurchase('2026-03-05', '', '100')
    await addReading('2026-03-01')
    await screen.byId('note-text').setValue('メモ')
    await screen.byId('note-submit').trigger('submit')
    await flushPromises()
    const item = screen.byId('reading-item')
    // 入力欄は、読み終えた日・学んだことの追加だけ（既存の記録の内容を直す入力は無い）
    const inputs = item.findAll('input').map((i) => i.attributes('data-testid'))
    expect(inputs.sort()).toEqual(['note-text', 'reading-finish-date'])
    expect(screen.byId('note-item').find('button').exists()).toBe(false)
    expect(screen.byId('purchase-item').find('input').exists()).toBe(false)
    expect(screen.byId('reading-finish-date').exists()).toBe(true)
  })

  it('日付は「2026年3月5日」の書き方に直す', () => {
    expect(formatDate('2026-03-05')).toBe('2026年3月5日')
    expect(formatDate('2026-12-31')).toBe('2026年12月31日')
  })
})
