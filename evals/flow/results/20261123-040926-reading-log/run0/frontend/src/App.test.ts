import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { flushPromises, mount } from '@vue/test-utils'
import App from './App.vue'
import * as api from './api'

vi.mock('./api')

const neko = { id: 1, title: '吾輩は猫である', author: '夏目漱石', isbn: '' }
const kokoro = { id: 2, title: 'こころ', author: '夏目漱石', isbn: '' }

afterEach(() => {
  document.body.innerHTML = ''
})

beforeEach(() => {
  vi.resetAllMocks()
  vi.mocked(api.listBooks).mockResolvedValue([neko, kokoro])
  vi.mocked(api.getBook).mockImplementation(async (id) => ({
    ...(id === 1 ? neko : kokoro),
    purchases: [],
    readings: [],
  }))
})

describe('画面全体', () => {
  it('AC-0005-05: 選択中の本を削除したら、その本の履歴を閉じる。別の本を削除しても、閉じない', async () => {
    const w = mount(App, { attachTo: document.body })
    await flushPromises()
    await w.get('[data-testid="select-1"]').trigger('click')
    await flushPromises()
    expect(w.text()).toContain('買った記録')
    vi.mocked(api.deleteBook).mockResolvedValue(undefined)
    await w.get('[data-testid="delete-2"]').trigger('click')
    await flushPromises()
    expect(w.text()).toContain('買った記録')
    await w.get('[data-testid="delete-1"]').trigger('click')
    await flushPromises()
    expect(w.text()).not.toContain('買った記録')
  })
})
