import { describe, it, expect } from 'vitest'
import { mount } from '@vue/test-utils'
import { parseJst } from '../../src/shop/jst'
import HomeView from '../../src/shop/HomeView.vue'

describe('FEAT-0001 トップの配置', () => {
  it('AC-0001-15 open-status は最初の見出しの直後にあり、nav の外にある', () => {
    const w = mount(HomeView, { props: { now: parseJst('2026-12-14T10:00')! } })
    const root = w.element as HTMLElement
    const first = root.firstElementChild!
    expect(first.tagName).toBe('H1')
    expect(first.nextElementSibling?.getAttribute('data-testid')).toBe('open-status')
    expect(w.find('nav [data-testid="open-status"]').exists()).toBe(false)
  })
  it('AC-0001-23 最初の見出しは店名「こむぎ堂」', () => {
    const w = mount(HomeView, { props: { now: parseJst('2026-12-14T10:00')! } })
    expect(w.get('h1').text()).toBe('こむぎ堂')
  })
})
