import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createMemoryHistory } from 'vue-router'
import App from './App.vue'
import { makeRouter } from './router'
import { errorMessage, clearError } from './error'
import { hasJapanese } from './api'
import { installFakeApi, type FakeServer } from './testing/fakeApi'

let server: FakeServer
let wrapper: VueWrapper

async function open(path: string) {
  const router = makeRouter(createMemoryHistory())
  router.push(path)
  await router.isReady()
  wrapper = mount(App, { global: { plugins: [router] } })
  await flushPromises()
  return router
}

const byId = (id: string) => wrapper.find(`[data-testid="${id}"]`)
const allById = (id: string) => wrapper.findAll(`[data-testid="${id}"]`)

async function register(title: string, author: string, isbn = '') {
  await byId('book-title').setValue(title)
  await byId('book-author').setValue(author)
  await byId('book-isbn').setValue(isbn)
  await byId('book-submit').trigger('submit')
  await flushPromises()
}

beforeEach(() => {
  clearError()
  server = installFakeApi()
})

afterEach(() => {
  wrapper?.unmount()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

describe('FEAT-0001 本の登録・一覧・削除の画面', () => {
  it('AC-0001-01: 題名・著者・ISBN を入れて登録すると、一覧に現れる', async () => {
    await open('/')
    await register('吾輩は猫である', '夏目漱石', '4-00-310101-4')
    expect(allById('book-item')).toHaveLength(1)
    expect(allById('book-item')[0].text()).toContain('吾輩は猫である')
    expect(byId('error-message').exists()).toBe(false)
    expect((byId('book-title').element as HTMLInputElement).value).toBe('')
  })

  it('AC-0001-03: バックエンドが返した誤りの日本語の文を、error-message にそのまま出して、成功で消す（検査の中身は Rust のテストで確かめる）', async () => {
    await open('/')
    await register('', '夏目漱石')
    expect(byId('error-message').text()).toContain('題名')
    await register('題名', '')
    expect(byId('error-message').text()).toContain('著者')
    await register('題名', '著者', '9784003101019')
    expect(byId('error-message').text()).toBe('ISBN のチェックディジットが合いません')
    expect(hasJapanese(byId('error-message').text())).toBe(true)
    expect(allById('book-item')).toHaveLength(0)
    await register('題名', '著者')
    expect(byId('error-message').exists()).toBe(false)
  })

  it('AC-0001-04: 一覧は登録した順に並ぶ', async () => {
    await open('/')
    await register('A', 'x')
    await register('B', 'x')
    const titles = allById('book-item').map((li) => li.find('.item-title').text())
    expect(titles).toEqual(['A', 'B'])
  })

  it('AC-0001-05: 本が 1 冊も無いとき、登録を促す案内を出す', async () => {
    await open('/')
    expect(byId('empty-state').text()).toContain('登録')
    expect(hasJapanese(byId('empty-state').text())).toBe(true)
    expect(allById('book-item')).toHaveLength(0)
    await register('A', 'x')
    expect(byId('empty-state').exists()).toBe(false)
  })

  it('画面を移ると、前の画面の知らせは消える', async () => {
    await open('/')
    await register('A', 'x')
    server.booksWithRecords.add(1)
    await allById('book-item')[0].trigger('click')
    await flushPromises()
    vi.spyOn(window, 'confirm').mockReturnValue(true)
    await byId('book-delete').trigger('click')
    await flushPromises()
    expect(byId('error-message').exists()).toBe(true)
    await byId('nav-books').trigger('click')
    await flushPromises()
    expect(byId('error-message').exists()).toBe(false)
  })

  it('AC-0001-07: 本を消すとき確認を出し、取り消せば消えず、承諾すれば消えて一覧へ戻る', async () => {
    await open('/')
    await register('A', 'x', '9784003101018')
    await allById('book-item')[0].trigger('click')
    await flushPromises()
    expect(byId('book-detail-title').text()).toBe('A')
    expect(byId('book-detail-isbn').text()).toBe('9784003101018')
    const confirm = vi.spyOn(window, 'confirm')
    confirm.mockReturnValueOnce(false)
    await byId('book-delete').trigger('click')
    await flushPromises()
    expect(server.books).toHaveLength(1)
    expect(byId('book-detail-title').exists()).toBe(true)
    confirm.mockReturnValueOnce(true)
    await byId('book-delete').trigger('click')
    await flushPromises()
    expect(server.books).toHaveLength(0)
    expect(byId('book-submit').exists()).toBe(true)
    expect(byId('empty-state').exists()).toBe(true)
  })

  it('AC-0001-08: 記録のある本を消そうとすると、消せない理由を日本語で出す', async () => {
    await open('/')
    await register('A', 'x')
    server.booksWithRecords.add(1)
    await allById('book-item')[0].trigger('click')
    await flushPromises()
    vi.spyOn(window, 'confirm').mockReturnValue(true)
    await byId('book-delete').trigger('click')
    await flushPromises()
    expect(server.books).toHaveLength(1)
    expect(byId('error-message').text()).toContain('消せません')
    expect(hasJapanese(errorMessage.value)).toBe(true)
  })

  it('バックエンドに届かないときも、日本語の知らせを出す', async () => {
    await open('/')
    server.offline = true
    await register('A', 'x')
    expect(byId('error-message').text()).toContain('接続できませんでした')
  })
})
