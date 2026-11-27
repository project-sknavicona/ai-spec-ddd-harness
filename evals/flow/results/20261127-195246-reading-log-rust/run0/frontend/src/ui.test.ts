import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import { ApiError, hasJapanese, request } from './api'
import { clearError } from './error'
import { installFakeApi, type FakeServer } from './testing/fakeApi'
import { openScreen, type Screen } from './testing/helpers'

let server: FakeServer
let screen: Screen | undefined

// 実行するフォルダーによらず、この（src/）フォルダーを基準に読む
const read = (path: string) => readFileSync(resolve(__dirname, '..', path), 'utf-8')

beforeEach(() => {
  clearError()
  server = installFakeApi()
  server.books.push({ id: 1, title: '本', author: '著者', isbn: null })
})

afterEach(() => {
  screen?.wrapper.unmount()
  screen = undefined
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

describe('FEAT-0004 画面の見やすさと使い勝手', () => {
  it('AC-0004-01: どの画面にも、ナビゲーションと見出しがあり、文言は日本語で、一覧は共通のスタイルで出る', async () => {
    server.purchases.push({ id: 10, book_id: 1, date: '2026-03-05', place: null, price: 100 })
    server.readings.push({ id: 11, book_id: 1, started: '2026-03-01', finished: null })
    for (const path of ['/', '/books/1', '/stats']) {
      screen = await openScreen(path)
      expect(screen.byId('nav-books').exists(), path).toBe(true)
      expect(screen.byId('nav-stats').exists(), path).toBe(true)
      expect(screen.wrapper.find('h1').exists(), path).toBe(true)
      expect(screen.wrapper.findAll('h2').length, path).toBeGreaterThan(0)
      const labels = [
        ...screen.wrapper.findAll('h1, h2, h3, button, label span, a, dt, .empty'),
      ].map((e) => e.text())
      // 「ISBN」は、日本語の画面でもそのまま使う略語なので、この 1 語だけは日本語の判定から外す
      for (const label of labels.filter((l) => l !== 'ISBN')) {
        expect(hasJapanese(label), `${path}: ${label}`).toBe(true)
      }
      screen.wrapper.unmount()
    }
    screen = await openScreen('/')
    expect(screen.byId('book-item').exists()).toBe(true)
    expect(screen.wrapper.find('ul.list li.list-item').exists()).toBe(true)
    screen.wrapper.unmount()
    screen = await openScreen('/stats')
    expect(screen.wrapper.findAll('.card dl.meta').length).toBe(1)
    for (const id of ['stats-books-finished', 'stats-readings-finished', 'stats-spent']) {
      expect((screen.byId(id).element as Element).closest('dl.meta'), id).not.toBeNull()
    }
    screen.wrapper.unmount()
    screen = await openScreen('/books/1')
    expect(screen.wrapper.findAll('ul.list').length).toBe(2)
    expect(screen.wrapper.find('.card').exists()).toBe(true)
    // 押すと、一覧・集計へ移る
    await screen.byId('nav-stats').trigger('click')
    await flushPromises()
    expect(screen.byId('stats-submit').exists()).toBe(true)
    await screen.byId('nav-books').trigger('click')
    await flushPromises()
    expect(screen.byId('book-submit').exists()).toBe(true)
  })

  it('AC-0004-02: 画面の幅に合わせる設定があり、固定の px の横幅が無く、横にはみ出さない作りである', () => {
    const html = read('index.html')
    expect(html).toMatch(/<meta\s+name="viewport"\s+content="width=device-width/)
    const css = read('src/style.css')
    // width に固定の px を書かない（max-width・min-width は別）
    const fixedWidths = css.match(/(^|[;{\s])width:\s*\d+(\.\d+)?px/g) ?? []
    expect(fixedWidths).toEqual([])
    // 画面の入れ物は割合で指定し、最大の幅を決めている
    expect(css).toMatch(/\.page\s*{[^}]*width:\s*100%/)
    expect(css).toMatch(/\.page\s*{[^}]*max-width:\s*960px/)
    // 入力は入れ物からはみ出さない
    expect(css).toMatch(/input\[type='text'\][^{]*{[^}]*width:\s*100%/)
    expect(css).toMatch(/max-width:\s*100%/)
    // 375px 以下の幅のための指定がある
    expect(css).toMatch(/@media\s*\(max-width:\s*480px\)/)
    // 長い題名や著者名も折り返す
    expect(css).toMatch(/\.item-title\s*{[^}]*overflow-wrap:\s*anywhere/)
    expect(css).toMatch(/\.item-sub\s*{[^}]*overflow-wrap:\s*anywhere/)
    expect(css).toMatch(/\.section-title\s*{[^}]*overflow-wrap:\s*anywhere/)
    // 一覧は折り返す
    expect(css).toMatch(/\.list-item\s*{[^}]*flex-wrap:\s*wrap/)
    // 表（table）を使う場合は、横にスクロールする入れ物に入れる。今は表を使わない
    const sources = [
      'src/App.vue',
      'src/views/BookListView.vue',
      'src/views/BookDetailView.vue',
      'src/views/StatsView.vue',
      'src/components/PurchaseSection.vue',
      'src/components/ReadingSection.vue',
    ].map(read)
    for (const source of sources) {
      if (source.includes('<table')) expect(css).toMatch(/overflow-x:\s*auto/)
    }
  })

  it('AC-0004-03: 日付は「2026年3月5日」の書き方で出て、入力欄は日付の入力である', async () => {
    server.purchases.push({ id: 10, book_id: 1, date: '2026-03-05', place: null, price: 100 })
    server.readings.push({ id: 11, book_id: 1, started: '2026-03-01', finished: null })
    screen = await openScreen('/books/1')
    expect(screen.byId('purchase-item').text()).toContain('2026年3月5日')
    expect(screen.byId('reading-item').text()).toContain('2026年3月1日')
    expect(screen.wrapper.text()).not.toContain('2026-03-05')
    for (const id of ['purchase-date', 'reading-started', 'reading-finished', 'reading-finish-date']) {
      expect(screen.byId(id).attributes('type'), id).toBe('date')
    }
    expect(screen.byId('purchase-price').attributes('type')).toBe('number')
  })

  it('AC-0004-04: できなかった操作は、どこが悪いかを日本語で出し、成功のあとは消える', async () => {
    screen = await openScreen('/')
    // 入力の誤り（400）
    await screen.byId('book-submit').trigger('submit')
    await flushPromises()
    expect(screen.byId('error-message').text()).toContain('題名')
    // 無いもの（404）
    screen.wrapper.unmount()
    clearError()
    screen = await openScreen('/books/99')
    expect(screen.byId('error-message').text()).toContain('見つかりません')
    // 画面を移ると、前の画面の知らせは消える
    await screen.byId('nav-books').trigger('click')
    await flushPromises()
    expect(screen.byId('error-message').exists()).toBe(false)
    screen.wrapper.unmount()
    // 今の状態でできない操作（409）
    server.readings.push({ id: 11, book_id: 1, started: '2026-03-01', finished: null })
    screen = await openScreen('/books/1')
    await screen.byId('reading-started').setValue('2026-04-01')
    await screen.byId('reading-submit').trigger('submit')
    await flushPromises()
    expect(screen.byId('error-message').text()).toContain('読み終えていない')
    // 成功した操作のあとは消える
    await screen.byId('reading-finish-date').setValue('2026-03-10')
    await screen.byId('reading-finish-submit').trigger('submit')
    await flushPromises()
    expect(screen.byId('error-message').exists()).toBe(false)
    // バックエンドに届かない
    server.offline = true
    await screen.byId('purchase-date').setValue('2026-03-05')
    await screen.byId('purchase-price').setValue('1')
    await screen.byId('purchase-submit').trigger('submit')
    await flushPromises()
    expect(screen.byId('error-message').text()).toContain('接続できません')
    expect(hasJapanese(screen.byId('error-message').text())).toBe(true)
  })

  it('AC-0004-04: 英語の文や状態コードだけの応答は、そのまま出さず日本語にする', async () => {
    for (const [status, body] of [
      [400, '{"error":"Bad Request"}'],
      [404, 'Not Found'],
      [409, '{"error":"Conflict"}'],
      [500, '<html>Internal Server Error</html>'],
    ] as const) {
      vi.stubGlobal('fetch', vi.fn(async () => new Response(body, { status })))
      const error = await request('GET', '/api/x').catch((e: unknown) => e)
      expect(error).toBeInstanceOf(ApiError)
      expect(hasJapanese((error as ApiError).message), String(status)).toBe(true)
      expect((error as ApiError).message).not.toMatch(/[A-Za-z]{4,}/)
    }
  })

  it('AC-0004-05: 確認は、本・買った記録・読んだ記録を消すときだけ出る', async () => {
    server.purchases.push({ id: 10, book_id: 1, date: '2026-03-05', place: null, price: 100 })
    server.readings.push({ id: 11, book_id: 1, started: '2026-03-01', finished: null })
    const confirm = vi.spyOn(window, 'confirm').mockReturnValue(false)
    screen = await openScreen('/books/1')
    for (const id of ['purchase-delete', 'reading-delete', 'book-delete']) {
      await screen.byId(id).trigger('click')
      await flushPromises()
    }
    expect(confirm).toHaveBeenCalledTimes(3)
    expect(server.purchases).toHaveLength(1)
    expect(server.readings).toHaveLength(1)
    expect(server.books).toHaveLength(1)
    // 記録・読み終え・学んだことの操作では、確認を出さない
    confirm.mockClear()
    await screen.byId('purchase-date').setValue('2026-04-01')
    await screen.byId('purchase-price').setValue('5')
    await screen.byId('purchase-submit').trigger('submit')
    await screen.byId('reading-finish-date').setValue('2026-03-02')
    await screen.byId('reading-finish-submit').trigger('submit')
    await flushPromises()
    await screen.byId('note-text').setValue('メモ')
    await screen.byId('note-submit').trigger('submit')
    await screen.byId('reading-started').setValue('2026-05-01')
    await screen.byId('reading-submit').trigger('submit')
    await flushPromises()
    screen.wrapper.unmount()
    screen = await openScreen('/')
    await screen.byId('book-title').setValue('新しい本')
    await screen.byId('book-author').setValue('著者')
    await screen.byId('book-submit').trigger('submit')
    await flushPromises()
    expect(server.purchases).toHaveLength(2)
    expect(server.notes).toHaveLength(1)
    expect(server.books).toHaveLength(2)
    // 読み終えた日が入り、読んだ記録がもう 1 件加わっている
    expect(server.readings.map((r) => [r.started, r.finished])).toEqual([
      ['2026-03-01', '2026-03-02'],
      ['2026-05-01', null],
    ])
    expect(confirm).not.toHaveBeenCalled()
    // 承諾したときに消えることは、books.test.ts（本）と records.test.ts（買った記録・読んだ記録）が確かめる
  })
})
