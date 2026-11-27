import { afterEach, describe, expect, it, vi } from 'vitest'
import { flushPromises } from '@vue/test-utils'
import { installFetch, type Call, type Reply } from '../testing/fetch'
import { mountAt } from '../testing/mount'

afterEach(() => vi.unstubAllGlobals())

const detail = {
  id: 1,
  title: '坊っちゃん',
  author: '夏目漱石',
  isbn: '9784101010014',
  purchases: [{ id: 1, book_id: 1, date: '2026-03-05', place: '神保町の古書店', price: 1200 }],
  readings: [
    {
      id: 10,
      book_id: 1,
      started: '2026-04-01',
      finished: '2026-04-10',
      notes: [{ id: 100, reading_id: 10, text: '語りが皮肉に満ちている' }],
    },
    { id: 11, book_id: 1, started: '2026-06-01', finished: null, notes: [] },
  ],
}

type Wrapper = Awaited<ReturnType<typeof mountAt>>['wrapper']

// GET は詳細を返し、そのほかは指定の応答を返す
function api(other: (c: Call) => Reply) {
  return installFetch((c) => (c.method === 'GET' ? { status: 200, json: detail } : other(c)))
}

const posts = (calls: Call[]) => calls.filter((c) => c.method !== 'GET')
const gets = (calls: Call[]) => calls.filter((c) => c.method === 'GET')
const value = (w: Wrapper, sel: string) => (w.find(sel).element as HTMLInputElement).value

describe('本の画面', () => {
  it('AC-0005-07 買った記録・読んだ記録・学んだことを表示する。読み終えた日が無い記録は「読書中」', async () => {
    api(() => ({ status: 200 }))
    const { wrapper } = await mountAt('/books/1')
    const purchase = wrapper.find('[data-testid="purchase-item"]').text()
    expect(purchase).toContain('2026-03-05')
    expect(purchase).toContain('神保町の古書店')
    expect(purchase).toContain('1,200 円')
    const finished = wrapper.find('[data-testid="reading-10"]').text()
    expect(finished).toContain('2026-04-01')
    expect(finished).toContain('2026-04-10')
    expect(finished).toContain('語りが皮肉に満ちている')
    expect(finished).not.toContain('読書中')
    const inProgress = wrapper.find('[data-testid="reading-11"]').text()
    expect(inProgress).toContain('2026-06-01')
    expect(inProgress).toContain('読書中')
  })

  it('AC-0005-08 買った記録を追加すると POST され、詳細を読み直す', async () => {
    const calls = api(() => ({ status: 201, json: {} }))
    const { wrapper } = await mountAt('/books/1')
    const before = gets(calls).length
    await wrapper.find('[data-testid="purchase-form"] input[name="date"]').setValue('2026-05-01')
    await wrapper.find('[data-testid="purchase-form"] input[name="place"]').setValue('駅前の書店')
    await wrapper.find('[data-testid="purchase-form"] input[name="price"]').setValue('900')
    await wrapper.find('[data-testid="purchase-form"]').trigger('submit')
    await flushPromises()
    const post = posts(calls)[0]
    expect(post.method).toBe('POST')
    expect(post.url).toBe('/api/books/1/purchases')
    expect(post.body).toEqual({ date: '2026-05-01', place: '駅前の書店', price: 900 })
    expect(typeof (post.body as { price: unknown }).price).toBe('number')
    expect(gets(calls).length).toBe(before + 1)
    expect(wrapper.find('[data-testid="purchase-form"] button').text()).toBe('買った記録を追加')
  })

  it('AC-0005-09 読み始めた日だけで読んだ記録を追加すると POST され、詳細を読み直す', async () => {
    const calls = api(() => ({ status: 201, json: {} }))
    const { wrapper } = await mountAt('/books/1')
    const before = gets(calls).length
    await wrapper.find('[data-testid="reading-form"] input[name="started"]').setValue('2026-07-01')
    await wrapper.find('[data-testid="reading-form"]').trigger('submit')
    await flushPromises()
    const post = posts(calls)[0]
    expect(post.url).toBe('/api/books/1/readings')
    expect(post.body).toEqual({ started: '2026-07-01' })
    expect(gets(calls).length).toBe(before + 1)
    expect(wrapper.find('[data-testid="reading-form"] button').text()).toBe('読んだ記録を追加')
  })

  it('AC-0005-10 読書中の記録に読み終えた日を入れると POST され、詳細を読み直す', async () => {
    const calls = api(() => ({ status: 200, json: {} }))
    const { wrapper } = await mountAt('/books/1')
    const before = gets(calls).length
    const form = '[data-testid="reading-11"] [data-testid="finish-form"]'
    await wrapper.find(`${form} input[name="finished"]`).setValue('2026-06-20')
    await wrapper.find(form).trigger('submit')
    await flushPromises()
    const post = posts(calls)[0]
    expect(post.url).toBe('/api/readings/11/finish')
    expect(post.body).toEqual({ finished: '2026-06-20' })
    expect(gets(calls).length).toBe(before + 1)
    expect(wrapper.find(`${form} button`).text()).toBe('読み終えた')
  })

  it('AC-0005-11 学んだことを追加すると POST され、詳細を読み直す', async () => {
    const calls = api(() => ({ status: 201, json: {} }))
    const { wrapper } = await mountAt('/books/1')
    const before = gets(calls).length
    const form = '[data-testid="reading-10"] [data-testid="note-form"]'
    await wrapper.find(`${form} input[name="text"]`).setValue('新しい学び')
    await wrapper.find(form).trigger('submit')
    await flushPromises()
    const post = posts(calls)[0]
    expect(post.url).toBe('/api/readings/10/notes')
    expect(post.body).toEqual({ text: '新しい学び' })
    expect(gets(calls).length).toBe(before + 1)
    expect(wrapper.find(`${form} button`).text()).toBe('学んだことを追加')
    // 読書中の記録にも、学んだことの口がある
    expect(wrapper.find('[data-testid="reading-11"] [data-testid="note-form"]').exists()).toBe(true)
  })

  it('AC-0005-12 日付の入力欄の初期値は空', async () => {
    api(() => ({ status: 201, json: {} }))
    const { wrapper } = await mountAt('/books/1')
    expect(value(wrapper, '[data-testid="purchase-form"] input[name="date"]')).toBe('')
    expect(value(wrapper, '[data-testid="reading-form"] input[name="started"]')).toBe('')
    expect(value(wrapper, '[data-testid="reading-11"] input[name="finished"]')).toBe('')
  })

  const checkNeedDate = async (_name: string, form: string) => {
    const calls = api(() => ({ status: 201, json: {} }))
    const { wrapper } = await mountAt('/books/1')
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
    await wrapper.find(form).trigger('submit')
    await flushPromises()
    expect(wrapper.find('[role="alert"]').text()).toContain('日付を入れてください')
    expect(posts(calls)).toHaveLength(0)
  }
  it('AC-0005-12 買った記録の日付が空なら API を呼ばず、「日付を入れてください」と示す', () => checkNeedDate('買った記録', '[data-testid="purchase-form"]'))
  it('AC-0005-12 読んだ記録の日付が空なら API を呼ばず、「日付を入れてください」と示す', () => checkNeedDate('読んだ記録', '[data-testid="reading-form"]'))
  it('AC-0005-12 読み終えた日の日付が空なら API を呼ばず、「日付を入れてください」と示す', () => checkNeedDate('読み終えた日', '[data-testid="reading-11"] [data-testid="finish-form"]'))

  it('AC-0005-13 削除すると DELETE が呼ばれ、成功したら本の一覧画面に戻る', async () => {
    const calls = installFetch((c) =>
      c.method === 'DELETE' ? { status: 204 } : c.url === '/api/books' ? { status: 200, json: [] } : { status: 200, json: detail },
    )
    const { wrapper, router } = await mountAt('/books/1')
    expect(wrapper.find('[data-testid="delete"]').text()).toBe('削除')
    await wrapper.find('[data-testid="delete"]').trigger('click')
    await flushPromises()
    const del = calls.find((c) => c.method === 'DELETE')!
    expect(del.url).toBe('/api/books/1')
    expect(router.currentRoute.value.fullPath).toBe('/')
  })

  it('AC-0005-20 削除が 409 なら「記録のある本は削除できません」と示し、本の画面にとどまる', async () => {
    api((c) => (c.method === 'DELETE' ? { status: 409, json: { error: 'conflict' } } : { status: 200 }))
    const { wrapper, router } = await mountAt('/books/1')
    await wrapper.find('[data-testid="delete"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('[role="alert"]').text()).toContain('記録のある本は削除できません')
    expect(router.currentRoute.value.fullPath).toBe('/books/1')
  })

  it('AC-0005-21 詳細が 404 なら「本が見つかりません」と示す', async () => {
    installFetch(() => ({ status: 404, json: { error: 'not_found' } }))
    const { wrapper } = await mountAt('/books/999')
    expect(wrapper.find('[role="alert"]').text()).toContain('本が見つかりません')
  })

  const checkBadRequest = async (_name: string, form: string, field: string, text: string, extra: Record<string, string>) => {
    const calls = api(() => ({ status: 400, json: { error: 'invalid_input' } }))
    const { wrapper } = await mountAt('/books/1')
    const before = gets(calls).length
    for (const [k, v] of Object.entries(extra)) await wrapper.find(`${form} input[name="${k}"]`).setValue(v)
    await wrapper.find(`${form} ${field}`).setValue(text)
    if (form === '[data-testid="purchase-form"]') await wrapper.find(`${form} input[name="date"]`).setValue('2026-05-01')
    await wrapper.find(form).trigger('submit')
    await flushPromises()
    expect(wrapper.find('[role="alert"]').text()).toContain('入力を確かめてください')
    expect(value(wrapper, `${form} ${field}`)).toBe(text)
    // 400 のときは、詳細を読み直さない
    expect(gets(calls).length).toBe(before)
  }
  it('AC-0005-22 買った記録の 400 は「入力を確かめてください」と示し、入力を消さない', () => checkBadRequest('買った記録', '[data-testid="purchase-form"]', 'input[name="place"]', '駅前', { date: '2026-05-01' }))
  it('AC-0005-22 読んだ記録の 400 は「入力を確かめてください」と示し、入力を消さない', () => checkBadRequest('読んだ記録', '[data-testid="reading-form"]', 'input[name="started"]', '2026-07-01', {}))
  it('AC-0005-22 学んだことの 400 は「入力を確かめてください」と示し、入力を消さない', () => checkBadRequest('学んだこと', '[data-testid="reading-10"] [data-testid="note-form"]', 'input[name="text"]', '学び', {}))

  it('AC-0005-23 読み終えた日の API が 409 なら「すでに読み終えています」と示し、詳細を読み直す', async () => {
    const calls = api(() => ({ status: 409, json: { error: 'conflict' } }))
    const { wrapper } = await mountAt('/books/1')
    const before = gets(calls).length
    const form = '[data-testid="reading-11"] [data-testid="finish-form"]'
    await wrapper.find(`${form} input[name="finished"]`).setValue('2026-06-20')
    await wrapper.find(form).trigger('submit')
    await flushPromises()
    expect(wrapper.find('[role="alert"]').text()).toContain('すでに読み終えています')
    expect(gets(calls).length).toBe(before + 1)
  })

  it('AC-0005-23 409 のあとの読み直しが失敗しても、「すでに読み終えています」を残す', async () => {
    let getCount = 0
    installFetch((c) => {
      if (c.method === 'GET') return ++getCount === 1 ? { status: 200, json: detail } : 'network'
      return { status: 409, json: { error: 'conflict' } }
    })
    const { wrapper } = await mountAt('/books/1')
    const form = '[data-testid="reading-11"] [data-testid="finish-form"]'
    await wrapper.find(`${form} input[name="finished"]`).setValue('2026-06-20')
    await wrapper.find(form).trigger('submit')
    await flushPromises()
    expect(wrapper.find('[role="alert"]').text()).toContain('すでに読み終えています')
  })

  const checkRecordNotFound = async (_name: string, form: string, field: string, text: string) => {
    api(() => ({ status: 404, json: { error: 'not_found' } }))
    const { wrapper } = await mountAt('/books/1')
    expect(wrapper.find('[role="alert"]').exists()).toBe(false)
    await wrapper.find(`${form} ${field}`).setValue(text)
    await wrapper.find(form).trigger('submit')
    await flushPromises()
    expect(wrapper.find('[role="alert"]').text()).toContain('記録が見つかりません')
  }
  it('AC-0005-24 読み終えた日の API が 404 なら「記録が見つかりません」と示す', () => checkRecordNotFound('読み終えた日', '[data-testid="reading-11"] [data-testid="finish-form"]', 'input[name="finished"]', '2026-06-20'))
  it('AC-0005-24 学んだことの API が 404 なら「記録が見つかりません」と示す', () => checkRecordNotFound('学んだこと', '[data-testid="reading-10"] [data-testid="note-form"]', 'input[name="text"]', '学び'))

  const checkBookNotFound = async (_name: string, form: string, fields: Record<string, string>) => {
    api(() => ({ status: 404, json: { error: 'not_found' } }))
    const { wrapper } = await mountAt('/books/1')
    for (const [k, v] of Object.entries(fields)) await wrapper.find(`${form} input[name="${k}"]`).setValue(v)
    await wrapper.find(form).trigger('submit')
    await flushPromises()
    expect(wrapper.find('[role="alert"]').text()).toContain('本が見つかりません')
  }
  it('AC-0005-24 買った記録を足す先の本が 404 なら「本が見つかりません」と示す', () => checkBookNotFound('買った記録', '[data-testid="purchase-form"]', { date: '2026-05-01' }))
  it('AC-0005-24 読んだ記録を足す先の本が 404 なら「本が見つかりません」と示す', () => checkBookNotFound('読んだ記録', '[data-testid="reading-form"]', { started: '2026-07-01' }))

  it('成功したあとは、入力欄を空に戻す', async () => {
    api(() => ({ status: 201, json: {} }))
    const { wrapper } = await mountAt('/books/1')
    const purchase = '[data-testid="purchase-form"]'
    await wrapper.find(`${purchase} input[name="date"]`).setValue('2026-05-01')
    await wrapper.find(`${purchase} input[name="place"]`).setValue('駅前')
    await wrapper.find(`${purchase} input[name="price"]`).setValue('900')
    await wrapper.find(purchase).trigger('submit')
    await flushPromises()
    for (const f of ['date', 'place', 'price']) expect(value(wrapper, `${purchase} input[name="${f}"]`)).toBe('')

    await wrapper.find('[data-testid="reading-form"] input[name="started"]').setValue('2026-07-01')
    await wrapper.find('[data-testid="reading-form"]').trigger('submit')
    await flushPromises()
    expect(value(wrapper, '[data-testid="reading-form"] input[name="started"]')).toBe('')

    const note = '[data-testid="reading-10"] [data-testid="note-form"]'
    await wrapper.find(`${note} input[name="text"]`).setValue('学び')
    await wrapper.find(note).trigger('submit')
    await flushPromises()
    expect(value(wrapper, `${note} input[name="text"]`)).toBe('')
  })

  it('AC-0005-08 金額が空なら price を送らず、API の 400 に任せる', async () => {
    const calls = api(() => ({ status: 400, json: { error: 'invalid_input' } }))
    const { wrapper } = await mountAt('/books/1')
    await wrapper.find('[data-testid="purchase-form"] input[name="date"]').setValue('2026-05-01')
    await wrapper.find('[data-testid="purchase-form"] input[name="place"]').setValue('駅前')
    await wrapper.find('[data-testid="purchase-form"]').trigger('submit')
    await flushPromises()
    const post = posts(calls)[0]
    expect(Object.keys(post.body as object)).not.toContain('price')
    expect(wrapper.find('[role="alert"]').text()).toContain('入力を確かめてください')
  })

  it('AC-0005-21 整数でない id の本の画面は、API を呼ばずに「本が見つかりません」と示す', async () => {
    const calls = api(() => ({ status: 200 }))
    const { wrapper } = await mountAt('/books/abc')
    expect(gets(calls)).toHaveLength(0)
    expect(wrapper.find('[role="alert"]').text()).toContain('本が見つかりません')
  })

  it('同じ画面で id だけが変わったら、その本の詳細を求め直す', async () => {
    const calls = installFetch((c) =>
      c.url === '/api/books/2' ? { status: 200, json: { ...detail, id: 2, title: '三四郎' } } : { status: 200, json: detail },
    )
    const { wrapper, router } = await mountAt('/books/1')
    await router.push('/books/2')
    await flushPromises()
    expect(calls.map((c) => c.url)).toContain('/api/books/2')
    expect(wrapper.find('h1').text()).toBe('三四郎')
  })

  it('AC-0005-26 通信に失敗したら、日本語で示す', async () => {
    installFetch((c) => (c.method === 'GET' ? { status: 200, json: detail } : 'network'))
    const { wrapper } = await mountAt('/books/1')
    await wrapper.find('[data-testid="delete"]').trigger('click')
    await flushPromises()
    expect(wrapper.find('[role="alert"]').text()).toContain('通信に失敗しました。もう一度お試しください')
  })

  it('AC-0005-27 読み終えた記録には「読み終えた」の操作を出さず、読書中の記録には出す', async () => {
    api(() => ({ status: 200 }))
    const { wrapper } = await mountAt('/books/1')
    expect(wrapper.find('[data-testid="reading-10"] [data-testid="finish-form"]').exists()).toBe(false)
    expect(wrapper.find('[data-testid="reading-10"] input[name="finished"]').exists()).toBe(false)
    expect(wrapper.find('[data-testid="reading-11"] [data-testid="finish-form"]').exists()).toBe(true)
  })

  it('AC-0005-26 本の詳細の読み込みが通信の失敗や 5xx でも、日本語で示す', async () => {
    installFetch(() => 'network')
    const first = await mountAt('/books/1')
    expect(first.wrapper.find('[role="alert"]').text()).toContain('通信に失敗しました。もう一度お試しください')
    vi.unstubAllGlobals()
    installFetch(() => ({ status: 502, json: { error: 'internal' } }))
    const second = await mountAt('/books/1')
    expect(second.wrapper.find('[role="alert"]').text()).toContain('通信に失敗しました。もう一度お試しください')
  })
})
