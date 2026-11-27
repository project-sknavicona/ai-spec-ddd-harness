// FEAT-0005 本の一覧・登録・削除の画面
import { describe, it, expect, afterEach } from 'vitest'
import { mount, enableAutoUnmount } from '@vue/test-utils'
import BookList from '../src/components/BookList.vue'
import { fakeApi, failure, flushPromises } from './helpers'

const natsume = { id: 1, title: '吾輩は猫である', author: '夏目漱石', isbn: null }

enableAutoUnmount(afterEach)

describe('一覧の画面', () => {
  it('AC-0005-01 本の題名と著者を一覧し、登録の入力欄とボタンがある', async () => {
    const api = fakeApi({ listBooks: async () => [natsume] })
    const w = mount(BookList, { attachTo: document.body, props: { api } })
    await flushPromises()
    expect(w.text()).toContain('吾輩は猫である')
    expect(w.text()).toContain('夏目漱石')
    expect(w.find('h1, h2').text()).toBe('本の一覧')
    expect(w.find('[data-testid="title"]').exists()).toBe(true)
    expect(w.find('[data-testid="author"]').exists()).toBe(true)
    expect(w.find('[data-testid="register"]').text()).toBe('登録')
  })

  it('AC-0005-01 本が無いときは「本がまだありません」と表示する', async () => {
    const w = mount(BookList, { attachTo: document.body, props: { api: fakeApi() } })
    await flushPromises()
    expect(w.text()).toContain('本がまだありません')
  })

  it('AC-0005-02 題名と著者を API に送り、成功したら一覧に加える', async () => {
    const api = fakeApi({
      createBook: async (title, author) => {
        calls.push([title, author])
        return { id: 2, title, author, isbn: null }
      },
    })
    const calls: string[][] = []
    const w = mount(BookList, { attachTo: document.body, props: { api } })
    await flushPromises()
    await w.find('[data-testid="title"]').setValue('坊っちゃん')
    await w.find('[data-testid="author"]').setValue('夏目漱石')
    await w.find('[data-testid="register"]').trigger('click')
    await flushPromises()
    expect(calls).toEqual([['坊っちゃん', '夏目漱石']])
    expect(w.text()).toContain('坊っちゃん')
    expect(w.text()).not.toContain('本がまだありません')
  })

  it('AC-0005-03 登録が 400 で失敗したら、要求は送られ、「登録できませんでした」と表示し、一覧は変わらない', async () => {
    let sent = 0
    const args: string[][] = []
    const api = fakeApi({
      listBooks: async () => [natsume],
      createBook: async (title, author) => {
        sent += 1
        args.push([title, author])
        throw failure(400)
      },
    })
    const w = mount(BookList, { attachTo: document.body, props: { api } })
    await flushPromises()
    await w.find('[data-testid="register"]').trigger('click')
    await flushPromises()
    expect(sent).toBe(1)
    expect(args).toEqual([['', '']]) // 空のまま API に送り、画面側では止めない
    expect(w.text()).toContain('登録できませんでした')
    expect(w.text()).not.toContain('エラー')
    expect(w.findAll('[data-testid="book"]')).toHaveLength(1)
  })

  it('AC-0005-07 削除が 409 で拒否されたら、理由を表示し、本は一覧に残る', async () => {
    const api = fakeApi({
      listBooks: async () => [natsume],
      deleteBook: async () => {
        throw failure(409)
      },
    })
    const w = mount(BookList, { attachTo: document.body, props: { api } })
    await flushPromises()
    await w.find('[data-testid="delete"]').trigger('click')
    await flushPromises()
    expect(w.text()).toContain('買った記録か読んだ記録がある本は削除できません')
    expect(w.text()).not.toContain('エラー')
    expect(w.text()).toContain('吾輩は猫である')
  })

  it('AC-0005-08 削除が成功したら、その本が一覧から消える', async () => {
    const deleted: number[] = []
    const api = fakeApi({
      listBooks: async () => [natsume, { id: 2, title: '坊っちゃん', author: '夏目漱石', isbn: null }],
      deleteBook: async (id) => {
        deleted.push(id)
      },
    })
    const w = mount(BookList, { attachTo: document.body, props: { api } })
    await flushPromises()
    await w.findAll('[data-testid="delete"]')[0].trigger('click')
    await flushPromises()
    expect(deleted).toEqual([1])
    expect(w.text()).not.toContain('吾輩は猫である')
    expect(w.text()).toContain('坊っちゃん')
  })

  it('本を選ぶと、select に id を渡す', async () => {
    const w = mount(BookList, { attachTo: document.body, props: { api: fakeApi({ listBooks: async () => [natsume] }) } })
    await flushPromises()
    await w.find('[data-testid="open"]').trigger('click')
    expect(w.emitted('select')).toEqual([[1]])
  })
})

describe('AI が決めた細部（detail/FEAT-0005.md）', () => {
  it('登録に成功したら入力欄を空にする', async () => {
    const w = mount(BookList, { attachTo: document.body, props: { api: fakeApi() } })
    await flushPromises()
    await w.find('[data-testid="title"]').setValue('坊っちゃん')
    await w.find('[data-testid="author"]').setValue('夏目漱石')
    await w.find('[data-testid="register"]').trigger('click')
    await flushPromises()
    expect((w.find('[data-testid="title"]').element as HTMLInputElement).value).toBe('')
    expect((w.find('[data-testid="author"]').element as HTMLInputElement).value).toBe('')
  })

  it('一覧の取得と、409 以外の削除の失敗は、それぞれの文言で示す', async () => {
    const w1 = mount(BookList, {
      attachTo: document.body,
      props: {
        api: fakeApi({
          listBooks: async () => {
            throw failure(500)
          },
        }),
      },
    })
    await flushPromises()
    expect(w1.text()).toContain('本の一覧を取得できませんでした')
    const w2 = mount(BookList, {
      attachTo: document.body,
      props: {
        api: fakeApi({
          listBooks: async () => [natsume],
          deleteBook: async () => {
            throw failure(404)
          },
        }),
      },
    })
    await flushPromises()
    await w2.find('[data-testid="delete"]').trigger('click')
    await flushPromises()
    expect(w2.text()).toContain('削除できませんでした')
    expect(w2.text()).not.toContain('買った記録か読んだ記録がある本は削除できません')
  })

  it('削除に成功したら、deleted に id を渡す', async () => {
    const w = mount(BookList, { attachTo: document.body, props: { api: fakeApi({ listBooks: async () => [natsume] }) } })
    await flushPromises()
    await w.find('[data-testid="delete"]').trigger('click')
    await flushPromises()
    expect(w.emitted('deleted')).toEqual([[1]])
  })
})
