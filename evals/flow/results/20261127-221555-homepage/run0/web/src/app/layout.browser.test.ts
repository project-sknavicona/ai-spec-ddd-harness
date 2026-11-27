import { describe, it, expect, vi } from 'vitest'
import { createApp, h, nextTick } from 'vue'
import { createMemoryHistory } from 'vue-router'
import App from '../App.vue'
import { createAppRouter } from './router'
import '../styles/base.css'

async function render(path: string) {
  document.body.innerHTML = '<div id="root"></div>'
  const router = createAppRouter(createMemoryHistory())
  await router.push(path)
  await router.isReady()
  createApp({ render: () => h(App, { clock: () => new Date('2026-12-14T01:00:00Z') }) }).use(router).mount('#root')
  await nextTick()
  await vi.waitFor(() => expect(document.querySelector('main')).not.toBeNull())
}

const px = (el: Element) => parseFloat(getComputedStyle(el).fontSize)
const TEXT = 'p, dd, dt, li, label, input, textarea, button, a, span'

function expectNoOverflowAndReadable(path: string) {
  const root = document.documentElement
  expect(root.scrollWidth, `${path} の内容の幅`).toBeLessThanOrEqual(root.clientWidth)
  expect(px(document.body), `${path} の本文の文字`).toBeGreaterThanOrEqual(16)
  for (const el of document.querySelectorAll(TEXT)) {
    expect(px(el), `${path} ${el.tagName} ${el.textContent?.slice(0, 20)}`).toBeGreaterThanOrEqual(16)
  }
}

describe('AC-0003-06 スマートフォンの幅（360px）', () => {
  it('どの画面も、横にスクロールできず、本文の文字は 16px 以上', async () => {
    expect(window.innerWidth).toBe(360)
    for (const path of ['/', '/products', '/shop', '/contact', '/unknown']) {
      await render(path)
      expectNoOverflowAndReadable(path)
    }
  })

  it('お問い合わせは、誤りの表示・受付後の表示でも、横にはみ出さない', async () => {
    await render('/contact')
    const q = (t: string) => document.querySelector(`[data-testid="${t}"]`) as HTMLElement
    q('contact-submit').click()
    await vi.waitFor(() => expect(q('error-message')).not.toBeNull())
    expectNoOverflowAndReadable('/contact（誤り）')
    const set = (t: string, v: string) => {
      const el = q(t) as HTMLInputElement
      el.value = v
      el.dispatchEvent(new Event('input'))
    }
    set('contact-name', 'あ'.repeat(50))
    set('contact-email', 'a@example.com')
    set('contact-message', 'あ'.repeat(300))
    q('contact-submit').click()
    await vi.waitFor(() => expect(q('contact-done')).not.toBeNull())
    expectNoOverflowAndReadable('/contact（受付後）')
  })
})

describe('AC-0003-08 見出しと本文は、どの画面でも同じ書体の組', () => {
  it('計算後の font-family が、見出しと本文で同じ', async () => {
    for (const path of ['/', '/products', '/shop', '/contact', '/unknown']) {
      await render(path)
      const body = getComputedStyle(document.body).fontFamily
      for (const h of document.querySelectorAll('h1, h2')) {
        expect(getComputedStyle(h).fontFamily, path).toBe(body)
      }
    }
  })
})
