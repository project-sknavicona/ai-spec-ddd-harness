import { describe, expect, it } from 'vitest'
import { mount } from '@vue/test-utils'
import { createRouter, createMemoryHistory } from 'vue-router'
import { appRoutes } from '../routes'
import App from '../app/App.vue'

const T = (id: string) => `[data-testid="${id}"]`

async function openContact(now = '2026-12-14T10:00') {
  const router = createRouter({ history: createMemoryHistory(), routes: appRoutes(true) })
  router.push(`/contact?now=${now}`)
  await router.isReady()
  return mount(App, { global: { plugins: [router] }, attachTo: document.body })
}
type W = Awaited<ReturnType<typeof openContact>>

const good = { name: '山田花子', email: 'hanako@example.com', message: '予約はできますか' }

async function send(w: W, v: Partial<typeof good> = {}) {
  const f = { ...good, ...v }
  await w.get(T('contact-name')).setValue(f.name)
  await w.get(T('contact-email')).setValue(f.email)
  await w.get(T('contact-message')).setValue(f.message)
  await w.get(T('contact-submit')).trigger('click')
}
const errorText = (w: W) => w.get(T('error-message')).text()
const rejected = (w: W) => expect(w.find(T('contact-done')).exists()).toBe(false)

describe('FEAT-0004 お問い合わせを送る', () => {
  it('AC-0004-01: 正しく入れて送ると contact-done が出て、error-message は出ない', async () => {
    const w = await openContact()
    await send(w)
    expect(w.find(T('contact-done')).exists()).toBe(true)
    expect(w.find(T('error-message')).exists()).toBe(false)
  })
  it('AC-0004-02: 名前 50 字・メールアドレス 254 字・メッセージ 1000 字は受け付ける', async () => {
    const w = await openContact()
    await send(w, { name: 'あ'.repeat(50), email: 'a'.repeat(249) + '@b.co', message: 'あ'.repeat(1000) })
    expect(w.find(T('contact-done')).exists()).toBe(true)
  })
  it('AC-0004-03: 名前が空なら、名前の誤りを知らせ、ほかの入力は残る', async () => {
    const w = await openContact()
    await send(w, { name: '' })
    expect(errorText(w)).toContain('お名前')
    rejected(w)
    expect((w.get(T('contact-email')).element as HTMLInputElement).value).toBe(good.email)
    expect((w.get(T('contact-message')).element as HTMLTextAreaElement).value).toBe(good.message)
  })
  it('AC-0004-04: メールアドレスが空なら、メールアドレスの誤りを知らせる', async () => {
    const w = await openContact()
    await send(w, { email: '' })
    expect(errorText(w)).toContain('メールアドレスを入力してください')
    expect(errorText(w)).not.toContain('お名前')
    rejected(w)
  })
  it('AC-0004-05: メッセージが空なら、お問い合わせ内容の誤りを知らせる', async () => {
    const w = await openContact()
    await send(w, { message: '' })
    expect(errorText(w)).toContain('お問い合わせ内容を入力してください')
    rejected(w)
  })
  it('AC-0004-06: メッセージが 1001 字なら、誤りを知らせる', async () => {
    const w = await openContact()
    await send(w, { message: 'あ'.repeat(1001) })
    expect(errorText(w)).toContain('お問い合わせ内容は 1000 字以内')
    rejected(w)
  })
  it('AC-0004-07: 名前が 51 字なら、誤りを知らせる', async () => {
    const w = await openContact()
    await send(w, { name: 'あ'.repeat(51) })
    expect(errorText(w)).toContain('お名前は 50 字以内')
    rejected(w)
  })
  it('AC-0004-08: メールアドレスが「hanako」（@ が無い）なら、誤りを知らせる', async () => {
    const w = await openContact()
    await send(w, { email: 'hanako' })
    expect(errorText(w)).toContain('メールアドレスの形が正しくありません')
    rejected(w)
  })
  it('AC-0004-09: 2026-12-14 に受け付けると、返信の目安は 2026-12-19 で、contact-submit は使えない', async () => {
    const w = await openContact('2026-12-14T10:00')
    await send(w)
    expect(w.get(T('contact-reply-by')).attributes('data-date')).toBe('2026-12-19')
    expect(w.get(T('contact-submit')).attributes('disabled')).toBeDefined()
  })
  it('AC-0004-10: 18:00 に受け付けても、返信の目安は 2026-12-19', async () => {
    const w = await openContact('2026-12-14T18:00')
    await send(w)
    expect(w.get(T('contact-reply-by')).attributes('data-date')).toBe('2026-12-19')
  })
  it('AC-0004-11: 火曜（定休日）に受け付けても、返信の目安は 2026-12-19', async () => {
    const w = await openContact('2026-12-15T10:00')
    await send(w)
    expect(w.get(T('contact-reply-by')).attributes('data-date')).toBe('2026-12-19')
  })
  it('AC-0004-12: 2026-12-30 に受け付けると、返信の目安は 2027-01-07', async () => {
    const w = await openContact('2026-12-30T10:00')
    await send(w)
    expect(w.get(T('contact-reply-by')).attributes('data-date')).toBe('2027-01-07')
  })
  it('AC-0004-13: メールアドレスが「a@b」（@ の後ろに . が無い）なら、誤りを知らせる', async () => {
    const w = await openContact()
    await send(w, { email: 'a@b' })
    expect(errorText(w)).toContain('メールアドレスの形が正しくありません')
    rejected(w)
  })
  it('AC-0004-14: メールアドレスが「@example.com」（@ の前が空）なら、誤りを知らせる', async () => {
    const w = await openContact()
    await send(w, { email: '@example.com' })
    expect(errorText(w)).toContain('メールアドレスの形が正しくありません')
    rejected(w)
  })
  it('AC-0004-15: 名前が空白だけなら、空とみなして誤りを知らせる', async () => {
    const w = await openContact()
    await send(w, { name: '   　 ' })
    expect(errorText(w)).toContain('お名前を入力してください')
    rejected(w)
  })
  it('AC-0004-16: 名前とメッセージが空なら、両方の誤りを知らせる', async () => {
    const w = await openContact()
    await send(w, { name: '', message: '' })
    expect(errorText(w)).toContain('お名前を入力してください')
    expect(errorText(w)).toContain('お問い合わせ内容を入力してください')
    expect(errorText(w)).not.toContain('メールアドレス')
    rejected(w)
  })
  it('AC-0004-17: 誤りがあっても、誤りのない項目の入力は残っている', async () => {
    const w = await openContact()
    await send(w, { email: 'hanako' })
    expect((w.get(T('contact-name')).element as HTMLInputElement).value).toBe(good.name)
    expect((w.get(T('contact-email')).element as HTMLInputElement).value).toBe('hanako')
    expect((w.get(T('contact-message')).element as HTMLTextAreaElement).value).toBe(good.message)
    expect(w.get(T('contact-email')).classes()).toContain('invalid')
    expect(w.get(T('contact-name')).classes()).not.toContain('invalid')
    const w2 = await openContact()
    await send(w2, { name: '' })
    expect((w2.get(T('contact-email')).element as HTMLInputElement).value).toBe(good.email)
    expect((w2.get(T('contact-message')).element as HTMLTextAreaElement).value).toBe(good.message)
    const w3 = await openContact()
    await send(w3, { message: 'あ'.repeat(1001) })
    expect((w3.get(T('contact-message')).element as HTMLTextAreaElement).value).toHaveLength(1001)
    expect((w3.get(T('contact-name')).element as HTMLInputElement).value).toBe(good.name)
  })
  it('AC-0004-02 の境界: メールアドレス 255 字は誤り、前後の空白は除いて受け付ける、絵文字は 1 字と数える', async () => {
    const w = await openContact()
    await send(w, { email: 'a'.repeat(250) + '@b.co' })
    expect(errorText(w)).toContain('メールアドレスは 254 字以内')
    const w2 = await openContact()
    await send(w2, { email: '  hanako@example.com  ' })
    expect(w2.find(T('contact-done')).exists()).toBe(true)
    const w3 = await openContact()
    await send(w3, { name: '👨‍👩‍👧'.repeat(50) })
    expect(w3.find(T('contact-done')).exists()).toBe(true)
  })
  it('AC-0004-18: 送ると、確認画面を挟まずに contact-done と contact-reply-by が出る', async () => {
    const w = await openContact()
    await w.get(T('contact-name')).setValue(good.name)
    await w.get(T('contact-email')).setValue(good.email)
    await w.get(T('contact-message')).setValue(good.message)
    await w.get(T('contact-submit')).trigger('click')
    // 同じ描画のうちに、確認の画面や操作を挟まずに出ている
    expect(w.find(T('contact-done')).exists()).toBe(true)
    expect(w.find(T('contact-reply-by')).exists()).toBe(true)
    expect(w.findAll('button')).toHaveLength(1)
  })
  it('AC-0004-19: 受け付けたあとは、もう一度押せず、contact-done は 1 つで、入力欄も変えられない', async () => {
    const w = await openContact()
    await send(w)
    await w.get(T('contact-submit')).trigger('click')
    expect(w.findAll(T('contact-done'))).toHaveLength(1)
    expect(w.get(T('contact-submit')).attributes('disabled')).toBeDefined()
    expect(w.get(T('contact-name')).attributes('disabled')).toBeDefined()
    expect(w.get(T('contact-email')).attributes('disabled')).toBeDefined()
    expect(w.get(T('contact-message')).attributes('disabled')).toBeDefined()
  })
})
