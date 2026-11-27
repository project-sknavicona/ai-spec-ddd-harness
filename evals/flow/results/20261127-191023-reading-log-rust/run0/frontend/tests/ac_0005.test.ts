// FEAT-0005 画面の共通（案内・日本語・書き方・幅）
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { fakeApi, flushPromises, open, tid } from './helpers'
import { formatDate, formatYen } from '../src/format'

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  document.body.innerHTML = ''
})

const BOOK = {
  id: 1,
  title: '吾輩は猫である',
  author: '夏目漱石',
  isbn: '9780306406157',
  purchases: [{ id: 1, book_id: 1, date: '2026-03-05', place: '神保町の書店', price: 1500 }],
  readings: [
    { id: 1, book_id: 1, started: '2026-02-01', finished: null, notes: [{ id: 1, reading_id: 1, text: '学び' }] },
    { id: 2, book_id: 1, started: '2025-01-01', finished: '2025-01-10', notes: [] },
  ],
}

function fullApi() {
  return fakeApi((c) => {
    if (c.path === '/api/books') return { status: 200, body: [{ id: 1, title: '吾輩は猫である', author: '夏目漱石', isbn: null }] }
    if (c.path === '/api/books/1') return { status: 200, body: BOOK }
    if (c.path.startsWith('/api/stats/yearly')) {
      return { status: 200, body: { year: 2026, books_finished: 1, readings_finished: 1, spent: 1500 } }
    }
  })
}

/** 利用者の入力した値（本の題名など）と ISBN を除いた、画面の文言 */
function uiText(wrapper: any): string {
  let t: string = wrapper.text()
  for (const user of ['吾輩は猫である', '夏目漱石', '9780306406157', '神保町の書店', '学び']) t = t.split(user).join('')
  return t.replace(/ISBN/g, '')
}

/** 属性（aria-label・title・placeholder・alt）の文言 */
function attrText(wrapper: any): string {
  const out: string[] = []
  wrapper.element.querySelectorAll('[aria-label],[title],[placeholder],[alt]').forEach((el: Element) => {
    for (const a of ['aria-label', 'title', 'placeholder', 'alt']) {
      const v = el.getAttribute(a)
      if (v) out.push(v)
    }
  })
  return out.join(' ').replace(/ISBN/g, '')
}

describe('AC-0005-01 どの画面にも案内があり、文言は日本語', () => {
  for (const path of ['/', '/books/1', '/stats']) {
    it(`${path} に nav-books と nav-stats がある`, async () => {
      fullApi()
      const { wrapper } = await open(path)
      expect(wrapper.find(tid('nav-books')).exists()).toBe(true)
      expect(wrapper.find(tid('nav-stats')).exists()).toBe(true)
    })
    it(`${path} の文言に、英字だけの単語は含まれない（ISBN を除く）`, async () => {
      fullApi()
      const { wrapper } = await open(path)
      expect(uiText(wrapper)).not.toMatch(/[A-Za-z]+/)
      expect(attrText(wrapper)).not.toMatch(/[A-Za-z]+/)
    })
    it(`${path} の空の状態・誤りの状態の文言にも、英字だけの単語は含まれない`, async () => {
      fakeApi((c) => {
        if (c.path === '/api/books') return { status: 200, body: [] }
        if (c.path === '/api/books/1')
          return { status: 200, body: { id: 1, title: '題', author: '著', isbn: null, purchases: [], readings: [] } }
        if (c.path.startsWith('/api/stats/yearly')) return { status: 400, body: { error: '年は 1000 から 9999 の整数で入力してください' } }
      })
      const { wrapper } = await open(path)
      let t: string = wrapper.text()
      for (const user of ['題', '著']) t = t.split(user).join('')
      expect(t.replace(/ISBN/g, '')).not.toMatch(/[A-Za-z]+/)
      expect(attrText(wrapper)).not.toMatch(/[A-Za-z]+/)
    })
  }
  it('削除の確認の文言は日本語', async () => {
    fullApi()
    const confirm = vi.spyOn(window, 'confirm').mockReturnValue(false)
    const { wrapper } = await open('/books/1')
    await wrapper.find(tid('book-delete')).trigger('click')
    expect(confirm).toHaveBeenCalledTimes(1)
    expect(String(confirm.mock.calls[0][0])).not.toMatch(/[A-Za-z]+/)
    expect(String(confirm.mock.calls[0][0])).toMatch(/[ぁ-んァ-ヶ一-龠]/)
  })
  for (const from of ['/', '/books/1', '/stats']) {
    it(`${from} から、押すと、それぞれ / と /stats へ移り、画面が切り替わる`, async () => {
      fullApi()
      const { wrapper, router } = await open(from)
      await wrapper.find(tid('nav-stats')).trigger('click')
      await flushPromises()
      expect(router.currentRoute.value.path).toBe('/stats')
      expect(wrapper.find(tid('stats-year')).exists()).toBe(true)
      await wrapper.find(tid('nav-books')).trigger('click')
      await flushPromises()
      expect(router.currentRoute.value.path).toBe('/')
      expect(wrapper.find(tid('book-submit')).exists()).toBe(true)
    })
  }
})

describe('AC-0005-02 API の日本語の理由をそのまま出す', () => {
  for (const status of [400, 404, 409]) {
    it(`${status} の理由が error-message に出て、次に成功すると消える`, async () => {
      let fail = true
      fakeApi((c) => {
        if (c.method === 'GET') return { status: 200, body: [] }
        if (fail) return { status: status, body: { error: `理由 ${status}` } }
        return { status: 201, body: { id: 1, title: '題', author: '著', isbn: null } }
      })
      const { wrapper } = await open('/')
      await wrapper.find(tid('book-submit')).trigger('click')
      await flushPromises()
      expect(wrapper.find(tid('error-message')).text()).toBe(`理由 ${status}`)
      fail = false
      await wrapper.find(tid('book-submit')).trigger('click')
      await flushPromises()
      expect(wrapper.find(tid('error-message')).exists()).toBe(false)
    })
  }
  it('本の画面の操作（買った記録）でも、理由が出て、次に成功すると消える', async () => {
    let fail: number | null = 409
    fakeApi((c) => {
      if (c.method === 'GET') return { status: 200, body: { id: 1, title: '題', author: '著', isbn: null, purchases: [], readings: [] } }
      if (fail) return { status: fail, body: { error: '本の画面の理由' } }
      return { status: 201, body: { id: 1, book_id: 1, date: '2026-03-05', place: null, price: 1 } }
    })
    const { wrapper } = await open('/books/1')
    await wrapper.find(tid('purchase-submit')).trigger('click')
    await flushPromises()
    expect(wrapper.find(tid('error-message')).text()).toBe('本の画面の理由')
    fail = null
    await wrapper.find(tid('purchase-submit')).trigger('click')
    await flushPromises()
    expect(wrapper.find(tid('error-message')).exists()).toBe(false)
  })
  it('本の画面の操作（読んだ記録・読み終えた日・学んだこと）でも、理由が出る', async () => {
    const detail = {
      id: 1, title: '題', author: '著', isbn: null, purchases: [],
      readings: [{ id: 1, book_id: 1, started: '2026-02-01', finished: null, notes: [] }],
    }
    fakeApi((c) => (c.method === 'GET' ? { status: 200, body: detail } : { status: 409, body: { error: `理由 ${c.method} ${c.path}` } }))
    const { wrapper } = await open('/books/1')
    for (const [testid, expected] of [
      ['reading-submit', '理由 POST /api/books/1/readings'],
      ['reading-finish-submit', '理由 PATCH /api/readings/1'],
      ['note-submit', '理由 POST /api/readings/1/notes'],
    ]) {
      await wrapper.find(tid(testid)).trigger('click')
      await flushPromises()
      expect(wrapper.find(tid('error-message')).text()).toBe(expected)
    }
  })
  it('年ごとの集計の操作でも、理由が出て、次に成功すると消える', async () => {
    let fail = true
    fakeApi(() => (fail ? { status: 400, body: { error: '集計の理由' } } : { status: 200, body: { year: 2026, books_finished: 0, readings_finished: 0, spent: 0 } }))
    const { wrapper } = await open('/stats')
    expect(wrapper.find(tid('error-message')).text()).toBe('集計の理由')
    fail = false
    await wrapper.find(tid('stats-submit')).trigger('click')
    await flushPromises()
    expect(wrapper.find(tid('error-message')).exists()).toBe(false)
  })
  it('本の画面を開けなかった（404）ときも、理由を出す', async () => {
    fakeApi(() => ({ status: 404, body: { error: '見つかりません' } }))
    const { wrapper } = await open('/books/1')
    expect(wrapper.find(tid('error-message')).text()).toBe('見つかりません')
  })
})

describe('AC-0005-04 通信の失敗・読めない応答', () => {
  const MSG = '通信に失敗しました。もう一度お試しください。'
  /** 読み込み（GET）は成功させ、操作（GET 以外）だけ失敗させる */
  function failOnlyOperations(failure: () => any) {
    vi.stubGlobal('fetch', vi.fn(async (_p: string, init?: RequestInit) => {
      if ((init?.method ?? 'GET') === 'GET') return { ok: true, status: 200, text: async () => '[]' }
      return failure()
    }))
  }
  it('通信が失敗したとき（読み込み）', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => { throw new TypeError('Failed to fetch') }))
    const { wrapper } = await open('/')
    expect(wrapper.find(tid('error-message')).text()).toBe(MSG)
  })
  it('通信が失敗したとき（操作）', async () => {
    failOnlyOperations(() => { throw new TypeError('Failed to fetch') })
    const { wrapper } = await open('/')
    expect(wrapper.find(tid('error-message')).exists()).toBe(false)
    await wrapper.find(tid('book-submit')).trigger('click')
    await flushPromises()
    expect(wrapper.find(tid('error-message')).text()).toBe(MSG)
  })
  it('本文が JSON でない応答（500 など）のとき（操作）、英語や内部の語を見せない', async () => {
    failOnlyOperations(() => ({ ok: false, status: 500, text: async () => '<html>Internal Server Error</html>' }))
    const { wrapper } = await open('/')
    expect(wrapper.find(tid('error-message')).exists()).toBe(false)
    await wrapper.find(tid('book-submit')).trigger('click')
    await flushPromises()
    expect(wrapper.find(tid('error-message')).text()).toBe(MSG)
    expect(wrapper.text()).not.toContain('Internal Server Error')
  })
  it('本文が JSON でない応答（読み込み）', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => ({ ok: false, status: 500, text: async () => '<html>Internal Server Error</html>' })))
    const { wrapper } = await open('/')
    expect(wrapper.find(tid('error-message')).text()).toBe(MSG)
    expect(wrapper.text()).not.toContain('Internal Server Error')
  })
  it('成功なのに本文が空・読めないときも、画面を落とさず通信失敗の文言を出す', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => ({ ok: true, status: 200, text: async () => '' })))
    const { wrapper } = await open('/')
    expect(wrapper.find(tid('error-message')).text()).toBe(MSG)
    expect(wrapper.find(tid('empty-state')).exists()).toBe(false)
  })
  it('本文を読む途中で失敗したとき', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => ({ ok: true, status: 200, text: async () => { throw new TypeError('aborted') } })))
    const { wrapper } = await open('/')
    expect(wrapper.find(tid('error-message')).text()).toBe(MSG)
  })
  it('本の画面と年ごとの集計の操作でも、通信の失敗の文言を出す', async () => {
    vi.stubGlobal('fetch', vi.fn(async (_p: string, init?: RequestInit) => {
      if ((init?.method ?? 'GET') === 'GET')
        return { ok: true, status: 200, text: async () => JSON.stringify({ id: 1, title: '題', author: '著', isbn: null, purchases: [], readings: [] }) }
      throw new TypeError('Failed to fetch')
    }))
    const { wrapper } = await open('/books/1')
    for (const t of ['purchase-submit', 'reading-submit']) {
      await wrapper.find(tid(t)).trigger('click')
      await flushPromises()
      expect(wrapper.find(tid('error-message')).text()).toBe(MSG)
    }
  })
  it('理由の無い誤りの本文のときも、同じ文言（detail に決めを書いた）', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => ({ ok: false, status: 500, text: async () => '{"detail":"oops"}' })))
    const { wrapper } = await open('/books/1')
    expect(wrapper.find(tid('error-message')).text()).toBe(MSG)
  })
})

describe('AC-0005-05 日付と金額の書き方', () => {
  it('formatDate は「2026年3月5日」の形（月日は 0 を付けない）', () => {
    expect(formatDate('2026-03-05')).toBe('2026年3月5日')
    expect(formatDate('2026-12-01')).toBe('2026年12月1日')
  })
  it('formatYen は 3 桁ごとにコンマを付けて「円」を付ける', () => {
    expect(formatYen(1500)).toBe('1,500 円')
    expect(formatYen(0)).toBe('0 円')
    expect(formatYen(1234567)).toBe('1,234,567 円')
  })
})

describe('AC-0005-06 幅と見た目の指定（自動で確かめるのは指定の有無まで）', () => {
  const html = readFileSync(resolve(__dirname, '../index.html'), 'utf-8')
  const css = readFileSync(resolve(__dirname, '../src/style.css'), 'utf-8')
  const main = readFileSync(resolve(__dirname, '../src/main.ts'), 'utf-8')
  it('画面の幅の指定（viewport）がある（属性の並びによらない）', () => {
    const meta = html.match(/<meta\b[^>]*>/g)?.find((m) => /name\s*=\s*"viewport"/.test(m)) ?? ''
    expect(meta).toMatch(/content\s*=\s*"[^"]*width=device-width/)
  })
  it('スタイルが画面に読み込まれている', () => {
    expect(main).toMatch(/import\s+['"]\.\/style\.css['"]/)
  })
  it('幅 640px 以下の media query があり、中身が空でない', () => {
    const m = css.match(/@media\s*\(max-width:\s*640px\)\s*\{([^@]*?\})\s*\}/)
    expect(m).not.toBeNull()
    expect(m![1]).toMatch(/[a-z-]+\s*:\s*[^;}]+/)
  })
  it('一覧・カードは、横にはみ出さない指定（折り返し）を持つ', () => {
    expect(css).toMatch(/overflow-wrap:\s*anywhere/)
    expect(css).toMatch(/\.card\s*\{[^}]*overflow-wrap:\s*anywhere/)
  })
  it('見出し（h1・h2）と余白の指定がある', () => {
    expect(css).toMatch(/\.page-header h1\s*\{[^}]*(font-size|margin)/)
    expect(css).toMatch(/\bh2\s*\{[^}]*(font-size|margin)/)
    expect(css).toMatch(/\.page\s*\{[^}]*padding/)
    expect(css).toMatch(/\.card\s*\{[^}]*(padding|margin)/)
  })
})
