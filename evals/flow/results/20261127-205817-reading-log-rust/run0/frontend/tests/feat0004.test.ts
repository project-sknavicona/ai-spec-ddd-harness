// @vitest-environment node
// FEAT-0004 画面の見た目・表記・誤りの知らせ。
// 実バックエンド（READINGLOG_DB を一時のファイルにして起動）と、実の画面（vite）と、実ブラウザ（Chromium）で確かめる。
import { describe, it, expect, beforeAll, afterAll } from 'vitest'
import { chromium, type Browser, type Page } from 'playwright'
import { createServer, type ViteDevServer } from 'vite'
import { spawn, execSync, type ChildProcess } from 'node:child_process'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

const API = 'http://127.0.0.1:8080'
const backendDir = resolve(__dirname, '../../backend')
let browser: Browser
let vite: ViteDevServer
let backend: ChildProcess
let dbDir: string
let base = ''

async function api(method: string, path: string, body?: unknown) {
  const res = await fetch(API + path, {
    method,
    headers: { 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  })
  const text = await res.text()
  return { status: res.status, body: text ? JSON.parse(text) : null }
}

async function addBook(title: string, author = '著者', isbn?: string) {
  const r = await api('POST', '/api/books', { title, author, isbn })
  expect(r.status).toBe(201)
  return r.body.id as number
}

async function waitForBackend() {
  for (let i = 0; i < 100; i++) {
    try {
      await fetch(API + '/api/books')
      return
    } catch {
      await new Promise((r) => setTimeout(r, 100))
    }
  }
  throw new Error('バックエンドが起動しません')
}

async function openPage(path: string, width = 1280): Promise<Page> {
  const page = await browser.newPage({ viewport: { width, height: 800 } })
  await page.goto(base + path)
  await page.waitForSelector('h1')
  return page
}

const tid = (id: string) => `[data-testid="${id}"]`

beforeAll(async () => {
  execSync('cargo build --release', { cwd: backendDir, stdio: 'ignore', timeout: 300_000 })
  dbDir = mkdtempSync(join(tmpdir(), 'readinglog-e2e-'))
  backend = spawn(join(backendDir, 'target/release/readinglog'), [], {
    env: { ...process.env, READINGLOG_DB: join(dbDir, 'e2e.sqlite') },
    stdio: 'ignore',
  })
  await waitForBackend()
  vite = await createServer({ root: resolve(__dirname, '..'), server: { host: '127.0.0.1', port: 5173 }, logLevel: 'silent' })
  await vite.listen()
  base = `http://127.0.0.1:${vite.config.server.port}`
  browser = await chromium.launch()
}, 400_000)

afterAll(async () => {
  await browser?.close()
  await vite?.close()
  backend?.kill()
  if (dbDir) rmSync(dbDir, { recursive: true, force: true })
})

describe('FEAT-0004 画面', () => {
  // AC-0004-01
  it('AC-0004-01 どの画面にも、見出しと、2 つの移動先がある', async () => {
    const id = await addBook('見出しの確認', '著者')
    for (const path of ['/', `/books/${id}`, '/stats']) {
      const page = await openPage(path)
      expect(await page.locator('h1').count()).toBe(1)
      expect(await page.locator(tid('nav-books')).count()).toBe(1)
      expect(await page.locator(tid('nav-stats')).count()).toBe(1)
      await page.close()
    }
    const page = await openPage('/')
    await page.click(tid('nav-stats'))
    await page.waitForURL('**/stats')
    await page.click(tid('nav-books'))
    await page.waitForURL(base + '/')
    await page.close()
  })

  // AC-0004-01（取得に失敗した本の画面）
  it('AC-0004-01 本の取得に失敗した画面にも、見出しと移動先がある', async () => {
    const page = await openPage('/books/999999')
    await page.waitForSelector(tid('error-message'))
    expect(await page.locator('h1').count()).toBe(1)
    expect(await page.locator(tid('nav-books')).count()).toBe(1)
    expect(await page.locator(tid('nav-stats')).count()).toBe(1)
    await page.close()
  })

  // AC-0004-02
  it('AC-0004-02 一覧の 1 冊は、題名・著者・ISBN の順に揃い、余白がある', async () => {
    await addBook('そろい 1', '著者 1', '9784003101018')
    await addBook('そろい 2', '著者 2')
    const page = await openPage('/')
    await page.waitForSelector(tid('book-item'))
    const rows = await page.$$eval(tid('book-item'), (els) =>
      els.map((el) => {
        const cs = getComputedStyle(el)
        return {
          order: [...el.children].map((c) => c.getAttribute('data-testid')),
          padding: parseFloat(cs.paddingTop) + parseFloat(cs.paddingBottom),
          height: el.getBoundingClientRect().height,
          font: parseFloat(cs.fontSize),
        }
      }),
    )
    expect(rows.length).toBeGreaterThanOrEqual(2)
    for (const r of rows) {
      expect(r.order).toEqual(['book-title-text', 'book-author-text', 'book-isbn-text'])
      expect(r.padding).toBeGreaterThan(0)
      expect(r.height).toBeGreaterThan(r.font)
    }
    await page.close()
  })

  // AC-0004-03
  it('AC-0004-03 見出しは本文より大きく、本文の外側に余白がある', async () => {
    const id = await addBook('余白の確認')
    for (const path of ['/', `/books/${id}`, '/stats']) {
      const page = await openPage(path)
      const m = await page.evaluate(() => {
        const px = (el: Element, p: string) => parseFloat(getComputedStyle(el).getPropertyValue(p))
        const main = document.querySelector('main')!
        return {
          h1: px(document.querySelector('h1')!, 'font-size'),
          body: px(document.body, 'font-size'),
          pad: px(main, 'padding-left') + px(main, 'padding-top'),
        }
      })
      expect(m.h1).toBeGreaterThan(m.body)
      expect(m.pad).toBeGreaterThan(0)
      await page.close()
    }
  })

  // AC-0004-04
  it('AC-0004-04 幅 1280px と 375px のどちらでも、横にはみ出さない', async () => {
    for (let i = 0; i < 30; i++) await addBook(`はみ出し確認 ${i}`, '著者', undefined)
    // 途中で折り返せない長い文字列も入れる
    const longId = await addBook('長い題名'.repeat(20) + 'x'.repeat(120), '著者'.repeat(30) + 'y'.repeat(120))
    const many = await addBook('記録の多い本', '著者')
    for (let i = 0; i < 20; i++) {
      const day = String((i % 27) + 1).padStart(2, '0')
      await api('POST', `/api/books/${many}/purchases`, { date: `2025-01-${day}`, place: '長い名前の書店'.repeat(8) + 'z'.repeat(100), price: 1234567 })
      const r = await api('POST', `/api/books/${many}/readings`, { started: `2024-01-${day}`, finished: `2024-02-${day}` })
      await api('POST', `/api/readings/${r.body.id}/notes`, { text: '学んだこと'.repeat(40) + 'w'.repeat(100) })
    }
    for (const width of [1280, 375]) {
      for (const path of ['/', `/books/${many}`, `/books/${longId}`, '/stats']) {
        const page = await openPage(path, width)
        await page.waitForLoadState('networkidle')
        const [scroll, client] = await page.evaluate(() => [
          document.documentElement.scrollWidth,
          document.documentElement.clientWidth,
        ])
        expect(scroll, `${path} 幅 ${width}`).toBeLessThanOrEqual(client)
        await page.close()
      }
    }
  })

  // AC-0004-05
  it('AC-0004-05 幅 375px では、登録の入力が縦に並び、画面の幅に収まる', async () => {
    const page = await openPage('/', 375)
    const boxes = []
    for (const id of ['book-title', 'book-author', 'book-isbn', 'book-submit']) {
      boxes.push((await page.locator(tid(id)).boundingBox())!)
    }
    for (let i = 1; i < boxes.length; i++) expect(boxes[i].y).toBeGreaterThanOrEqual(boxes[i - 1].y + boxes[i - 1].height)
    for (const b of boxes) expect(b.x + b.width).toBeLessThanOrEqual(375)
    await page.close()
  })

  async function bookWithPurchases() {
    const id = await addBook('金額の確認')
    for (const price of [1500, 12000, 0]) {
      await api('POST', `/api/books/${id}/purchases`, { date: '2026-03-01', place: '店', price })
    }
    return id
  }

  // AC-0004-06
  it('AC-0004-06 金額は、3 桁ごとのコンマと「円」で出る', async () => {
    const id = await bookWithPurchases()
    const page = await openPage(`/books/${id}`)
    await page.waitForSelector(tid('purchase-item'))
    const prices = await page.locator(tid('purchase-item') + ' .amount').allInnerTexts()
    expect(prices).toEqual(['1,500 円', '12,000 円', '0 円'])
    await page.close()
  })

  // AC-0004-07
  it('AC-0004-07 日付は、YYYY-MM-DD の書き方で出る', async () => {
    const id = await addBook('日付の確認')
    await api('POST', `/api/books/${id}/purchases`, { date: '2026-03-01', place: '店', price: 1 })
    await api('POST', `/api/books/${id}/readings`, { started: '2026-04-01', finished: '2026-04-20' })
    const page = await openPage(`/books/${id}`)
    await page.waitForSelector(tid('reading-item'))
    const purchase = await page.locator(tid('purchase-item')).innerText()
    const reading = await page.locator(tid('reading-item')).first().innerText()
    expect(purchase).toContain('2026-03-01')
    expect(reading).toContain('2026-04-01')
    expect(reading).toContain('2026-04-20')
    expect(purchase + reading).not.toMatch(/\d{4}\/\d{1,2}\/\d{1,2}/)
    await page.close()
  })

  async function errorAfter(page: Page, action: () => Promise<void>) {
    await action()
    await page.waitForSelector(tid('error-message'))
    return (await page.locator(tid('error-message')).innerText()).trim()
  }

  // AC-0004-08
  it('AC-0004-08 題名が空なら、日本語の知らせが出る', async () => {
    const page = await openPage('/')
    const msg = await errorAfter(page, async () => {
      await page.fill(tid('book-author'), '著者')
      await page.click(tid('book-submit'))
    })
    expect(msg).toBe('題名を入力してください')
    await page.close()
  })

  // AC-0004-09
  it('AC-0004-09 ISBN の検査用の数字が合わなければ、日本語の知らせが出る', async () => {
    const page = await openPage('/')
    const msg = await errorAfter(page, async () => {
      await page.fill(tid('book-title'), '本')
      await page.fill(tid('book-author'), '著者')
      await page.fill(tid('book-isbn'), '9784003101019')
      await page.click(tid('book-submit'))
    })
    expect(msg).toBe('ISBN のチェックディジットが合いません')
    await page.close()
  })

  // AC-0004-10
  it('AC-0004-10 日付が空なら、どの入力がどう悪いかが出る', async () => {
    const id = await addBook('日付の誤り')
    const page = await openPage(`/books/${id}`)
    const msg1 = await errorAfter(page, async () => {
      await page.fill(tid('purchase-place'), '店')
      await page.fill(tid('purchase-price'), '100')
      await page.click(tid('purchase-submit'))
    })
    expect(msg1).toBe('日付は YYYY-MM-DD の形で入力してください')
    await page.reload()
    await page.waitForSelector('h1')
    const msg2 = await errorAfter(page, async () => {
      await page.click(tid('reading-submit'))
    })
    expect(msg2).toBe('日付は YYYY-MM-DD の形で入力してください')
    await page.close()
  })

  // AC-0004-11
  it('AC-0004-11 正しく登録できたら、知らせは消える', async () => {
    const page = await openPage('/')
    await errorAfter(page, async () => {
      await page.click(tid('book-submit'))
    })
    await page.fill(tid('book-title'), '知らせが消える')
    await page.fill(tid('book-author'), '著者')
    await page.click(tid('book-submit'))
    await page.waitForSelector(tid('book-item') + ':has-text("知らせが消える")')
    expect(await page.locator(tid('error-message')).count()).toBe(0)
    await page.close()
  })

  // AC-0004-12
  it('AC-0004-12 接続できないときは、日本語の知らせが出る', async () => {
    const page = await browser.newPage()
    await page.route('**/api/**', (route) => route.abort())
    await page.goto(base + '/')
    await page.waitForSelector(tid('error-message'))
    expect((await page.locator(tid('error-message')).innerText()).trim()).toBe('サーバーに接続できません')
    await page.close()
  })

  // AC-0004-13
  it('AC-0004-13 サーバーが 500 を返したときは、日本語の知らせが出る', async () => {
    const page = await browser.newPage()
    await page.route('**/api/**', (route) => route.fulfill({ status: 500, body: 'Internal Server Error' }))
    await page.goto(base + '/')
    await page.waitForSelector(tid('error-message'))
    expect((await page.locator(tid('error-message')).innerText()).trim()).toBe('サーバーでエラーが起きました')
    await page.close()
  })

  // AC-0004-12（登録するとき）
  it('AC-0004-12 本を登録するとき接続できなければ、日本語の知らせが出る', async () => {
    const page = await openPage('/')
    await page.route('**/api/books', (route, req) => (req.method() === 'POST' ? route.abort() : route.continue()))
    await page.fill(tid('book-title'), '本')
    await page.fill(tid('book-author'), '著者')
    await page.click(tid('book-submit'))
    await page.waitForSelector(tid('error-message'))
    expect((await page.locator(tid('error-message')).innerText()).trim()).toBe('サーバーに接続できません')
    await page.close()
  })

  // AC-0004-13（登録するとき）
  it('AC-0004-13 本を登録するとき 500 なら、日本語の知らせが出る', async () => {
    const page = await openPage('/')
    await page.route('**/api/books', (route, req) =>
      req.method() === 'POST' ? route.fulfill({ status: 500, body: 'Internal Server Error' }) : route.continue(),
    )
    await page.fill(tid('book-title'), '本')
    await page.fill(tid('book-author'), '著者')
    await page.click(tid('book-submit'))
    await page.waitForSelector(tid('error-message'))
    expect((await page.locator(tid('error-message')).innerText()).trim()).toBe('サーバーでエラーが起きました')
    await page.close()
  })

  // AC-0004-14（本文が空・JSON でない 400）
  it('AC-0004-14 400 でも本文が読めないときは、日本語の知らせが出る', async () => {
    const page = await browser.newPage()
    await page.route('**/api/books', (route, req) =>
      req.method() === 'POST' ? route.fulfill({ status: 400, body: 'Bad Request' }) : route.continue(),
    )
    await page.goto(base + '/')
    await page.waitForSelector(tid('book-submit'))
    await page.click(tid('book-submit'))
    await page.waitForSelector(tid('error-message'))
    const msg = (await page.locator(tid('error-message')).innerText()).trim()
    expect(msg).toBe('操作できませんでした')
    expect(msg).not.toMatch(/Bad Request|^\d+$/)
    await page.close()
  })

  // AC-0004-14
  it('AC-0004-14 400 のときは、本文の error の文がそのまま出る', async () => {
    const page = await browser.newPage()
    await page.route('**/api/books', (route, req) =>
      req.method() === 'POST'
        ? route.fulfill({ status: 400, contentType: 'application/json', body: JSON.stringify({ error: 'テスト用の日本語の誤りです' }) })
        : route.continue(),
    )
    await page.goto(base + '/')
    await page.waitForSelector(tid('book-submit'))
    await page.click(tid('book-submit'))
    await page.waitForSelector(tid('error-message'))
    const msg = (await page.locator(tid('error-message')).innerText()).trim()
    expect(msg).toBe('テスト用の日本語の誤りです')
    expect(msg).not.toMatch(/^\d+$/)
    await page.close()
  })

  // AC-0004-12（実バックエンドを止めた状態。ほかのテストがバックエンドを使うので、最後に置く）
  it('AC-0004-12 実バックエンドが止まっているとき、一覧でも登録でも「サーバーに接続できません」と出る', async () => {
    const page = await openPage('/')
    backend.kill()
    await new Promise((r) => setTimeout(r, 500))
    await page.click(tid('nav-stats'))
    await page.click(tid('nav-books'))
    await page.waitForSelector(tid('error-message'))
    expect((await page.locator(tid('error-message')).innerText()).trim()).toBe('サーバーに接続できません')
    await page.fill(tid('book-title'), '本')
    await page.fill(tid('book-author'), '著者')
    await page.click(tid('book-submit'))
    await page.waitForFunction(
      (sel) => document.querySelector(sel)?.textContent?.includes('サーバーに接続できません'),
      tid('error-message'),
    )
    await page.close()
  })
})
