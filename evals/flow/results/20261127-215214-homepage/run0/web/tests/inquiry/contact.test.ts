import { describe, it, expect, vi, afterEach } from 'vitest'
import { mount } from '@vue/test-utils'
import ContactView from '../../src/inquiry/ContactView.vue'
import { parseJst, toJst } from '../../src/shop/jst'

const T = (id: string) => `[data-testid="${id}"]`

async function submit(
  now: string | ReturnType<typeof toJst>,
  v: { name?: string; email?: string; message?: string } = {},
) {
  const w = mount(ContactView, { props: { now: typeof now === 'string' ? parseJst(now)! : now } })
  await w.get(T('contact-name')).setValue(v.name ?? '山田太郎')
  await w.get(T('contact-email')).setValue(v.email ?? 'taro@example.com')
  await w.get(T('contact-message')).setValue(v.message ?? '予約はできますか')
  await w.get('form').trigger('submit')
  return w
}
const NOW = '2026-12-14T10:00'
const errorText = (w: Awaited<ReturnType<typeof submit>>) => w.get(T('error-message')).text()

afterEach(() => vi.restoreAllMocks())

describe('FEAT-0004 お問い合わせ', () => {
  it('AC-0004-01 誤りが無ければ受け付けたと出て、誤りは出ない', async () => {
    const w = await submit(NOW)
    expect(w.find(T('contact-done')).exists()).toBe(true)
    expect(w.find(T('error-message')).exists()).toBe(false)
  })
  it('AC-0004-02 名前が空', async () => {
    const w = await submit(NOW, { name: '' })
    expect(errorText(w)).toContain('お名前')
    expect(errorText(w)).toContain('入力してください')
    expect(w.find(T('contact-done')).exists()).toBe(false)
  })
  it('AC-0004-03 メールアドレスが空', async () => {
    const w = await submit(NOW, { email: '' })
    expect(errorText(w)).toContain('メールアドレス')
    expect(errorText(w)).toContain('入力してください')
    expect(w.find(T('contact-done')).exists()).toBe(false)
  })
  it('AC-0004-04 メールアドレスに @ が無い', async () => {
    const w = await submit(NOW, { email: 'taro' })
    expect(errorText(w)).toContain('メールアドレス')
    expect(errorText(w)).toContain('形が正しくありません')
    expect(w.find(T('contact-done')).exists()).toBe(false)
  })
  it('AC-0004-05 本文が空', async () => {
    const w = await submit(NOW, { message: '' })
    expect(errorText(w)).toContain('お問い合わせの内容')
    expect(errorText(w)).toContain('入力してください')
    expect(w.find(T('contact-done')).exists()).toBe(false)
  })
  it('AC-0004-06 名前が空白だけ（空白・全角空白）は、空のときと同じ誤り', async () => {
    const w = await submit(NOW, { name: ' 　 ' })
    expect(errorText(w)).toContain('お名前')
    expect(errorText(w)).toContain('入力してください')
  })
  it('AC-0004-07 すべて空なら、3 つの項目それぞれの誤りが 1 つの error-message に出る', async () => {
    const w = await submit(NOW, { name: '', email: '', message: '' })
    expect(w.findAll(T('error-message'))).toHaveLength(1)
    const t = errorText(w)
    expect(t).toContain('お名前')
    expect(t).toContain('メールアドレス')
    expect(t).toContain('お問い合わせの内容')
    expect(w.get(T('error-message')).findAll('li')).toHaveLength(3)
    expect(w.find(T('contact-done')).exists()).toBe(false)
  })
  it('AC-0004-13 本文が空白だけ', async () => {
    const w = await submit(NOW, { message: ' 　\n ' })
    expect(errorText(w)).toContain('お問い合わせの内容')
    expect(errorText(w)).toContain('入力してください')
    expect(w.find(T('contact-done')).exists()).toBe(false)
  })
  it('AC-0004-14 形が正しくないメールアドレス（a@・@b・a@@b・空白入り）は受け付けない', async () => {
    for (const email of ['a@', '@b', 'a@@b', 'a b@example.com']) {
      const w = await submit(NOW, { email })
      expect(errorText(w)).toContain('メールアドレス')
      expect(errorText(w)).toContain('形が正しくありません')
      expect(w.find(T('contact-done')).exists()).toBe(false)
    }
  })
  it('AC-0004-08 月曜に受け付けると、返信の目安は 12/19（土）', async () => {
    const w = await submit(NOW)
    const el = w.get(T('contact-reply-by'))
    expect(el.attributes('data-date')).toBe('2026-12-19')
    expect(el.text()).toContain('12月19日（土）')
  })
  it('AC-0004-09 休みの日（12/31）に受け付けると、2027-01-07', async () => {
    const w = await submit('2026-12-31T10:00')
    expect(w.get(T('contact-reply-by')).attributes('data-date')).toBe('2027-01-07')
  })
  it('AC-0004-10 営業時間外でも、受け付けた日は日本時間の暦日', async () => {
    const w = await submit('2026-12-14T19:00')
    expect(w.get(T('contact-reply-by')).attributes('data-date')).toBe('2026-12-19')
  })
  it('AC-0004-11 誤りがあるとき、contact-reply-by は出ない', async () => {
    const w = await submit(NOW, { name: '' })
    expect(w.find(T('contact-reply-by')).exists()).toBe(false)
  })
  it('AC-0004-16 世界協定時 12/14 16:00 は日本時間の 12/15 で、返信の目安は 12/19', async () => {
    const w = await submit(toJst(new Date('2026-12-14T16:00:00Z')))
    expect(w.get(T('contact-reply-by')).attributes('data-date')).toBe('2026-12-19')
  })
  it('AC-0004-12 受け付けても、送信・保存・ログ出力が起きない', async () => {
    const fetchSpy = vi.fn()
    vi.stubGlobal('fetch', fetchSpy)
    const xhrOpen = vi.spyOn(XMLHttpRequest.prototype, 'open')
    const beacon = vi.fn()
    Object.defineProperty(navigator, 'sendBeacon', { value: beacon, configurable: true })
    const setItem = vi.spyOn(Storage.prototype, 'setItem')
    const cookieSet = vi.spyOn(document, 'cookie', 'set')
    const logs = (['log', 'info', 'warn', 'error', 'debug'] as const).map((k) =>
      vi.spyOn(console, k).mockImplementation(() => {}),
    )
    await submit(NOW)
    expect(fetchSpy).not.toHaveBeenCalled()
    expect(xhrOpen).not.toHaveBeenCalled()
    expect(beacon).not.toHaveBeenCalled()
    expect(setItem).not.toHaveBeenCalled()
    expect(cookieSet).not.toHaveBeenCalled()
    logs.forEach((l) => expect(l).not.toHaveBeenCalled())
    vi.unstubAllGlobals()
  })
  it('AC-0004-15 誤りがあるときも送信せず、内容が URL に載らない', async () => {
    const fetchSpy = vi.fn()
    vi.stubGlobal('fetch', fetchSpy)
    const before = location.href
    const w = mount(ContactView, { props: { now: parseJst(NOW)! } })
    await w.get(T('contact-message')).setValue('秘密')
    const event = new Event('submit', { cancelable: true })
    w.get('form').element.dispatchEvent(event)
    expect(event.defaultPrevented).toBe(true)
    expect(fetchSpy).not.toHaveBeenCalled()
    expect(location.href).toBe(before)
    expect(location.href).not.toContain('秘密')
    vi.unstubAllGlobals()
  })
})
