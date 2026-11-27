import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createRouter, createMemoryHistory } from 'vue-router'
import { appRoutes } from '../routes'
import App from '../app/App.vue'

async function openHome(path: string) {
  const router = createRouter({ history: createMemoryHistory(), routes: appRoutes(true) })
  router.push(path)
  await router.isReady()
  return mount(App, { global: { plugins: [router] } })
}

describe('FEAT-0001 トップの画面', () => {
  it('AC-0001-01: ?now=2026-12-14T10:00 で open-status は「営業中」', async () => {
    const w = await openHome('/?now=2026-12-14T10:00')
    expect(w.get('[data-testid="open-status"]').text()).toBe('営業中')
  })
  it('AC-0001-05: ?now=2026-12-15T10:00 で open-status は「本日休業」', async () => {
    const w = await openHome('/?now=2026-12-15T10:00')
    expect(w.get('[data-testid="open-status"]').text()).toBe('本日休業')
  })
  it('AC-0001-03: ?now=2026-12-14T18:00 で open-status は「営業時間外」', async () => {
    const w = await openHome('/?now=2026-12-14T18:00')
    expect(w.get('[data-testid="open-status"]').text()).toBe('営業時間外')
  })
  it('AC-0001-20: open-status は本文で最初に出る内容（店名の見出しの直後）', async () => {
    const w = await openHome('/?now=2026-12-14T10:00')
    const main = w.get('main').element
    const heading = main.querySelector('h1')!
    const status = main.querySelector('[data-testid="open-status"]')!
    const blocks = Array.from(main.children)
    const card = status.closest('section')!
    expect(blocks.indexOf(card)).toBe(blocks.indexOf(heading.closest('header')!) + 1)
    expect(card.firstElementChild).toBe(status)
  })
})
