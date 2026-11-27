import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import BookList from './BookList.vue'
import * as api from './api'
import { ApiError } from './errors'

vi.mock('./api')

const neko = { id: 1, title: '吾輩は猫である', author: '夏目漱石', isbn: '' }
const kokoro = { id: 2, title: 'こころ', author: '夏目漱石', isbn: '' }

// form の submit は、document に付いていないと jsdom で起きないので、付けて、終わったら外す。
afterEach(() => {
  document.body.innerHTML = ''
})

beforeEach(() => {
  vi.resetAllMocks()
})

async function show(books = [neko, kokoro]) {
  vi.mocked(api.listBooks).mockResolvedValue(books)
  const w = mount(BookList, { attachTo: document.body })
  await flushPromises()
  return w
}

describe('本の一覧の画面', () => {
  it('AC-0005-01: 本を、API が返した順に、題名と著者とともに表示する', async () => {
    const w = await show()
    const items = w.findAll('[data-testid="book"]').map((li) => li.text())
    expect(items).toHaveLength(2)
    expect(items[0]).toContain('吾輩は猫である')
    expect(items[0]).toContain('夏目漱石')
    expect(items[1]).toContain('こころ')
  })

  it('AC-0005-01: 本が無いときは「本がまだありません」と表示する', async () => {
    const w = await show([])
    expect(w.text()).toContain('本がまだありません')
  })

  it('AC-0005-02: 題名と著者を入れて「登録」を押すと、API を呼び、一覧に加える', async () => {
    const w = await show([neko])
    vi.mocked(api.createBook).mockResolvedValue(kokoro)
    await w.get('[data-testid="title"]').setValue('こころ')
    await w.get('[data-testid="author"]').setValue('夏目漱石')
    await w.get('[data-testid="register"]').trigger('click')
    await flushPromises()
    expect(api.createBook).toHaveBeenCalledWith({ title: 'こころ', author: '夏目漱石' })
    expect(w.findAll('[data-testid="book"]')).toHaveLength(2)
  })

  it('AC-0005-02: 題名が空のときは、API を呼ばず、「題名と著者を入れてください」と表示する', async () => {
    const w = await show([neko])
    await w.get('[data-testid="author"]').setValue('夏目漱石')
    await w.get('[data-testid="register"]').trigger('click')
    await flushPromises()
    expect(api.createBook).not.toHaveBeenCalled()
    expect(w.text()).toContain('題名と著者を入れてください')
  })

  it('AC-0005-02: 題名か著者が空白だけのときも、API を呼ばず、「題名と著者を入れてください」と表示する', async () => {
    const w = await show([neko])
    await w.get('[data-testid="title"]').setValue('　 ')
    await w.get('[data-testid="author"]').setValue('夏目漱石')
    await w.get('[data-testid="register"]').trigger('click')
    await flushPromises()
    expect(api.createBook).not.toHaveBeenCalled()
    expect(w.text()).toContain('題名と著者を入れてください')
  })

  it('AC-0005-07: 削除で API が 404 を返すと、一覧は直前のままで、「通信に失敗しました。もう一度お試しください」と表示する', async () => {
    const w = await show()
    vi.mocked(api.deleteBook).mockRejectedValue(new ApiError(404))
    await w.get('[data-testid="delete-1"]').trigger('click')
    await flushPromises()
    expect(w.findAll('[data-testid="book"]')).toHaveLength(2)
    expect(w.text()).toContain('通信に失敗しました。もう一度お試しください')
  })

  it('AC-0005-02: API が 400 を返したときは、「入力を確かめてください」と表示し、入力欄の値を残す', async () => {
    const w = await show([neko])
    vi.mocked(api.createBook).mockRejectedValue(new ApiError(400))
    await w.get('[data-testid="title"]').setValue('こころ')
    await w.get('[data-testid="author"]').setValue('夏目漱石')
    await w.get('[data-testid="isbn"]').setValue('9784003101019')
    await w.get('[data-testid="register"]').trigger('click')
    await flushPromises()
    expect(w.text()).toContain('入力を確かめてください')
    expect((w.get('[data-testid="title"]').element as HTMLInputElement).value).toBe('こころ')
    expect((w.get('[data-testid="isbn"]').element as HTMLInputElement).value).toBe('9784003101019')
    expect(w.findAll('[data-testid="book"]')).toHaveLength(1)
  })

  it('AC-0005-05: 記録の無い本を削除すると一覧から消える', async () => {
    const w = await show()
    vi.mocked(api.deleteBook).mockResolvedValue(undefined)
    await w.get('[data-testid="delete-1"]').trigger('click')
    await flushPromises()
    expect(api.deleteBook).toHaveBeenCalledWith(1)
    const items = w.findAll('[data-testid="book"]').map((li) => li.text())
    expect(items).toHaveLength(1)
    expect(items[0]).toContain('こころ')
  })

  it('AC-0005-05: 削除に成功したときだけ、削除した本の id を知らせる', async () => {
    const w = await show()
    vi.mocked(api.deleteBook).mockRejectedValueOnce(new ApiError(409)).mockResolvedValueOnce(undefined)
    await w.get('[data-testid="delete-2"]').trigger('click')
    await flushPromises()
    expect(w.emitted('removed')).toBeUndefined()
    await w.get('[data-testid="delete-1"]').trigger('click')
    await flushPromises()
    expect(w.emitted('removed')).toEqual([[1]])
  })

  it('AC-0005-05: 記録のある本は、API が 409 を返し、一覧に残り、「記録のある本は削除できません」と表示する', async () => {
    const w = await show()
    vi.mocked(api.deleteBook).mockRejectedValue(new ApiError(409))
    await w.get('[data-testid="delete-2"]').trigger('click')
    await flushPromises()
    expect(w.findAll('[data-testid="book"]')).toHaveLength(2)
    expect(w.text()).toContain('記録のある本は削除できません')
  })

  it('AC-0005-07: 登録で API が 500 を返すと、一覧と入力欄の値は直前のままで、「通信に失敗しました。もう一度お試しください」と表示する', async () => {
    const w = await show()
    vi.mocked(api.createBook).mockRejectedValue(new ApiError(500))
    await w.get('[data-testid="title"]').setValue('三四郎')
    await w.get('[data-testid="author"]').setValue('夏目漱石')
    await w.get('[data-testid="register"]').trigger('click')
    await flushPromises()
    expect(w.text()).toContain('通信に失敗しました。もう一度お試しください')
    expect(w.findAll('[data-testid="book"]')).toHaveLength(2)
    expect((w.get('[data-testid="title"]').element as HTMLInputElement).value).toBe('三四郎')
  })

  it('AC-0005-07: 登録で API につながらないときも、同じ文言を表示する', async () => {
    const w = await show()
    vi.mocked(api.createBook).mockRejectedValue(new TypeError('Failed to fetch'))
    await w.get('[data-testid="title"]').setValue('三四郎')
    await w.get('[data-testid="author"]').setValue('夏目漱石')
    await w.get('[data-testid="register"]').trigger('click')
    await flushPromises()
    expect(w.text()).toContain('通信に失敗しました。もう一度お試しください')
    expect(w.findAll('[data-testid="book"]')).toHaveLength(2)
  })

  it('AC-0005-07: 一覧の画面を開いたときに API が 500 を返すと、同じ文言を表示する', async () => {
    vi.mocked(api.listBooks).mockRejectedValue(new ApiError(500))
    const w = mount(BookList, { attachTo: document.body })
    await flushPromises()
    expect(w.text()).toContain('通信に失敗しました。もう一度お試しください')
    expect(w.text()).not.toContain('本がまだありません')
  })
})
