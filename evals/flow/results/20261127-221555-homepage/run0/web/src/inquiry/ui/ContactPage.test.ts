import { describe, it, expect, vi, afterEach } from 'vitest'
import { mount } from '@vue/test-utils'
import { parseJst } from '../../storefront/domain/jst'
import ContactPage from './ContactPage.vue'

const at = (s: string) => parseJst(s)!
const id = (w: ReturnType<typeof mount>, t: string) => w.get(`[data-testid="${t}"]`)
const has = (w: ReturnType<typeof mount>, t: string) => w.find(`[data-testid="${t}"]`).exists()

async function fill(w: ReturnType<typeof mount>, name: string, email: string, message: string) {
  await id(w, 'contact-name').setValue(name)
  await id(w, 'contact-email').setValue(email)
  await id(w, 'contact-message').setValue(message)
}
const page = (now: string, closedExtra: string[] = []) =>
  mount(ContactPage, { props: { now: at(now), calendar: { closedExtra } }, attachTo: document.body })

afterEach(() => {
  vi.unstubAllGlobals()
  document.body.innerHTML = ''
})

describe('お問い合わせの画面', () => {
  it('AC-0002-01 受け付けたことと返信の目安の日付を出し、どこにも送らない', async () => {
    const fetchSpy = vi.fn()
    vi.stubGlobal('fetch', fetchSpy)
    const w = page('2026-12-14T10:00')
    await fill(w, '山田', 'a@example.com', '予約はできますか')
    await id(w, 'contact-submit').trigger('click')
    expect(has(w, 'contact-done')).toBe(true)
    expect(id(w, 'contact-reply-by').text()).toBe('2026年12月19日（土）')
    expect(id(w, 'contact-reply-by').attributes('data-date')).toBe('2026-12-19')
    expect(has(w, 'error-message')).toBe(false)
    expect(fetchSpy).not.toHaveBeenCalled()
  })

  it('AC-0002-02 受付日が休みでも、営業時間外でも、年末年始をまたいでも、目安日が合う', async () => {
    const dates: string[] = []
    for (const now of ['2026-12-15T10:00', '2026-12-14T18:30', '2026-12-29T10:00']) {
      const w = page(now)
      await fill(w, '山田', 'a@example.com', 'x')
      await id(w, 'contact-submit').trigger('click')
      dates.push(id(w, 'contact-reply-by').attributes('data-date')!)
    }
    expect(dates).toEqual(['2026-12-19', '2026-12-19', '2027-01-06'])
  })

  it('AC-0002-03 空の項目は受け付けず、項目ごとの誤りを出し、入力は消えない', async () => {
    const w = page('2026-12-14T10:00')
    await fill(w, '', 'a@example.com', '本文')
    await id(w, 'contact-submit').trigger('click')
    expect(has(w, 'contact-done')).toBe(false)
    expect(id(w, 'error-message').text()).toContain('お名前を入力してください')
    expect((id(w, 'contact-email').element as HTMLInputElement).value).toBe('a@example.com')
    expect((id(w, 'contact-message').element as HTMLTextAreaElement).value).toBe('本文')

    const cases: [string, string, string, string[]][] = [
      ['山田', '', '本文', ['メールアドレスを入力してください']],
      ['山田', 'a@example.com', '', ['お問い合わせ内容を入力してください']],
      ['', '', '', ['お名前を入力してください', 'メールアドレスを入力してください', 'お問い合わせ内容を入力してください']],
      ['  ', ' ', ' \n ', ['お名前を入力してください', 'メールアドレスを入力してください', 'お問い合わせ内容を入力してください']],
    ]
    for (const [n, e, m, expected] of cases) {
      const x = page('2026-12-14T10:00')
      await fill(x, n, e, m)
      await id(x, 'contact-submit').trigger('click')
      expect(has(x, 'contact-done')).toBe(false)
      const items = x.findAll('[data-testid="error-message"] li').map((li) => li.text())
      expect(items).toEqual(expected)
    }
  })

  it('AC-0002-04 メールアドレスの形が正しくない', async () => {
    const w = page('2026-12-14T10:00')
    for (const email of ['abc', 'a@', '@b']) {
      await fill(w, '山田', email, '本文')
      await id(w, 'contact-submit').trigger('click')
      expect(has(w, 'contact-done'), email).toBe(false)
      expect(id(w, 'error-message').text(), email).toContain('メールアドレスの形が正しくありません')
    }
  })

  it('AC-0002-05 本文は 1000 字までは受け付け、1001 字は受け付けない', async () => {
    const a = page('2026-12-14T10:00')
    await fill(a, '山田', 'a@example.com', 'あ'.repeat(1000))
    await id(a, 'contact-submit').trigger('click')
    expect(has(a, 'contact-done')).toBe(true)
    const b = page('2026-12-14T10:00')
    await fill(b, '山田', 'a@example.com', 'あ'.repeat(1001))
    await id(b, 'contact-submit').trigger('click')
    expect(has(b, 'contact-done')).toBe(false)
    expect(id(b, 'error-message').text()).toContain('お問い合わせ内容は 1000 字までです')
  })

  it('AC-0002-06 名前は 50 字までは受け付け、51 字は受け付けない', async () => {
    const a = page('2026-12-14T10:00')
    await fill(a, 'あ'.repeat(50), 'a@example.com', 'x')
    await id(a, 'contact-submit').trigger('click')
    expect(has(a, 'contact-done')).toBe(true)
    const b = page('2026-12-14T10:00')
    await fill(b, 'あ'.repeat(51), 'a@example.com', 'x')
    await id(b, 'contact-submit').trigger('click')
    expect(has(b, 'contact-done')).toBe(false)
    expect(id(b, 'error-message').text()).toContain('お名前は 50 字までです')
  })

  it('AC-0002-07 誤りは 1 つの error-message にまとめて並ぶ', async () => {
    const w = page('2026-12-14T10:00')
    await fill(w, '', 'abc', 'x')
    await id(w, 'contact-submit').trigger('click')
    expect(w.findAll('[data-testid="error-message"]')).toHaveLength(1)
    const t = id(w, 'error-message').text()
    expect(t).toContain('お名前を入力してください')
    expect(t).toContain('メールアドレスの形が正しくありません')
  })

  it('AC-0002-08 受け付けたあと、入力欄は空に戻る', async () => {
    const w = page('2026-12-14T10:00')
    await fill(w, '山田', 'a@example.com', '本文')
    await id(w, 'contact-submit').trigger('click')
    for (const t of ['contact-name', 'contact-email', 'contact-message']) {
      expect((id(w, t).element as HTMLInputElement).value, t).toBe('')
    }
  })

  it('AC-0002-09 続けて送ると、あらためて検査し、受付済みの表示は消える', async () => {
    const w = page('2026-12-14T10:00')
    await fill(w, '山田', 'a@example.com', '本文')
    await id(w, 'contact-submit').trigger('click')
    expect(has(w, 'contact-done')).toBe(true)
    await id(w, 'contact-submit').trigger('click')
    expect(has(w, 'contact-done')).toBe(false)
    const items = w.findAll('[data-testid="error-message"] li').map((li) => li.text())
    expect(items).toEqual(['お名前を入力してください', 'メールアドレスを入力してください', 'お問い合わせ内容を入力してください'])
  })

  it('AC-0002-10 臨時休業の日付を足すと、返信の目安日は 12-20', async () => {
    const w = page('2026-12-14T10:00', ['2026-12-17'])
    await fill(w, '山田', 'a@example.com', '本文')
    await id(w, 'contact-submit').trigger('click')
    expect(id(w, 'contact-reply-by').attributes('data-date')).toBe('2026-12-20')
  })
})
