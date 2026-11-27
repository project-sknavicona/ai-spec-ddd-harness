import { afterEach, describe, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import { createRouter, createMemoryHistory } from 'vue-router'
import ContactPage from '../../src/contact/ContactPage.vue'
import { replyBy, validateInquiry } from '../../src/contact/domain/inquiry'
import { toJapanDate } from '../../src/contact/domain/japan-time'

const VALID = { name: 'こむぎ太郎', email: 'taro@example.jp', message: 'パンの予約はできますか。' }
type Input = Partial<typeof VALID> & { now?: string }

async function send(input: Input = {}, path?: string) {
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/contact', component: ContactPage }] })
  router.push(path ?? (input.now ? `/contact?now=${input.now}` : '/contact'))
  await router.isReady()
  const w = mount(ContactPage, { global: { plugins: [router] } })
  const v = { ...VALID, ...input }
  await w.get('[data-testid="contact-name"]').setValue(v.name)
  await w.get('[data-testid="contact-email"]').setValue(v.email)
  await w.get('[data-testid="contact-message"]').setValue(v.message)
  await w.get('form').trigger('submit')
  await flushPromises()
  return w
}
type W = Awaited<ReturnType<typeof send>>
const errors = (w: W) => w.findAll('[data-testid="error-message"]').map((e) => ({ field: e.attributes('data-field'), text: e.text() }))
const accepted = (w: W) => w.find('[data-testid="contact-done"]').exists()
const replyOf = (w: W) => ({ text: w.get('[data-testid="contact-reply-by"]').text(), date: w.get('[data-testid="contact-reply-by"]').attributes('data-date') })

const NAME_REQUIRED = 'お名前を入力してください'
const NAME_LONG = 'お名前は 50 字以内で入力してください'
const MAIL_REQUIRED = 'メールアドレスを入力してください'
const MAIL_FORM = 'メールアドレスの形が正しくありません'
const MSG_REQUIRED = 'お問い合わせ内容を入力してください'
const MSG_LONG = 'お問い合わせ内容は 1,000 字以内で入力してください'

afterEach(() => vi.useRealTimers())

describe('FEAT-0003 入力の決まり（REQ-0003-01）', () => {
  it('AC-0003-01 名前が空', async () => {
    const w = await send({ name: '' })
    expect(errors(w)).toEqual([{ field: 'name', text: NAME_REQUIRED }])
    expect(accepted(w)).toBe(false)
  })
  it('AC-0003-02 名前が全角空白と半角空白だけ', async () => {
    expect(errors(await send({ name: '　 　' }))).toEqual([{ field: 'name', text: NAME_REQUIRED }])
  })
  it('AC-0003-03 名前が 51 字', async () => {
    expect(errors(await send({ name: 'あ'.repeat(51) }))).toEqual([{ field: 'name', text: NAME_LONG }])
  })
  it('AC-0003-04 名前が 50 字', async () => {
    expect(accepted(await send({ name: 'あ'.repeat(50) }))).toBe(true)
  })
  it('AC-0003-05 名前が前後に空白を付けて 50 字', async () => {
    expect(accepted(await send({ name: ` 　${'あ'.repeat(50)} 　` }))).toBe(true)
  })
  it('AC-0003-06 本文が空', async () => {
    expect(errors(await send({ message: '' }))).toEqual([{ field: 'message', text: MSG_REQUIRED }])
  })
  it('AC-0003-07 本文が全角空白だけ', async () => {
    expect(errors(await send({ message: '　　' }))).toEqual([{ field: 'message', text: MSG_REQUIRED }])
  })
  it('AC-0003-08 本文が 1,001 字', async () => {
    expect(errors(await send({ message: 'あ'.repeat(1001) }))).toEqual([{ field: 'message', text: MSG_LONG }])
  })
  it('AC-0003-09 本文が 1,000 字', async () => {
    expect(accepted(await send({ message: 'あ'.repeat(1000) }))).toBe(true)
  })
  it('AC-0003-10 本文が前後に空白を付けて 1,000 字', async () => {
    expect(accepted(await send({ message: `　 ${'あ'.repeat(1000)} 　` }))).toBe(true)
  })
  it('AC-0003-11 本文の途中に空白がある', async () => {
    expect(accepted(await send({ message: 'パンの 予約は　できますか' }))).toBe(true)
    expect(validateInquiry({ ...VALID, message: ' a b ' }).value?.message).toBe('a b')
  })
  it('AC-0003-12 絵文字を含む本文が、文字の数で 1,000 字', async () => {
    expect(accepted(await send({ message: '😀'.repeat(1000) }))).toBe(true)
    expect(errors(await send({ message: '😀'.repeat(1001) }))).toEqual([{ field: 'message', text: MSG_LONG }])
  })
})

describe('FEAT-0003 メールアドレス（REQ-0003-02）', () => {
  it('AC-0003-13 メールアドレスが空', async () => {
    const w = await send({ email: '' })
    expect(errors(w)).toEqual([{ field: 'email', text: MAIL_REQUIRED }])
    expect(accepted(w)).toBe(false)
  })
  it('AC-0003-14 形が正しくない「abc」', async () => {
    const w = await send({ email: 'abc' })
    expect(errors(w)).toEqual([{ field: 'email', text: MAIL_FORM }])
    expect(accepted(w)).toBe(false)
  })
  it('AC-0003-15 形が正しくない「a@b」', async () => {
    const w = await send({ email: 'a@b' })
    expect(errors(w)).toEqual([{ field: 'email', text: MAIL_FORM }])
    expect(accepted(w)).toBe(false)
  })
  it('AC-0003-16 形が正しくない「@b.jp」', async () => {
    const w = await send({ email: '@b.jp' })
    expect(errors(w)).toEqual([{ field: 'email', text: MAIL_FORM }])
    expect(accepted(w)).toBe(false)
  })
  it('AC-0003-17 形が正しくない「a@.jp」', async () => {
    const w = await send({ email: 'a@.jp' })
    expect(errors(w)).toEqual([{ field: 'email', text: MAIL_FORM }])
    expect(accepted(w)).toBe(false)
  })
  it('AC-0003-18 形が正しくない「a@b.」', async () => {
    const w = await send({ email: 'a@b.' })
    expect(errors(w)).toEqual([{ field: 'email', text: MAIL_FORM }])
    expect(accepted(w)).toBe(false)
  })
  it('AC-0003-19 形が正しくない「a@b@c.jp」', async () => {
    const w = await send({ email: 'a@b@c.jp' })
    expect(errors(w)).toEqual([{ field: 'email', text: MAIL_FORM }])
    expect(accepted(w)).toBe(false)
  })
  it('AC-0003-20 形が正しくない「a b@c.jp」', async () => {
    const w = await send({ email: 'a b@c.jp' })
    expect(errors(w)).toEqual([{ field: 'email', text: MAIL_FORM }])
    expect(accepted(w)).toBe(false)
  })
  it('AC-0003-21 形が正しくない「あ@b.jp」', async () => {
    const w = await send({ email: 'あ@b.jp' })
    expect(errors(w)).toEqual([{ field: 'email', text: MAIL_FORM }])
    expect(accepted(w)).toBe(false)
  })
  it('AC-0003-22 形が正しくない「ａ＠ｂ．ｊｐ」', async () => {
    const w = await send({ email: 'ａ＠ｂ．ｊｐ' })
    expect(errors(w)).toEqual([{ field: 'email', text: MAIL_FORM }])
    expect(accepted(w)).toBe(false)
  })
  it('AC-0003-23 前後に空白があるメールアドレスは、取り除いて受け付ける', async () => {
    expect(accepted(await send({ email: ' a@b.jp ' }))).toBe(true)
    expect(validateInquiry({ ...VALID, email: ' a@b.jp ' }).value?.email).toBe('a@b.jp')
  })
  it('AC-0003-24 a@b.co.jp は受け付ける', async () => {
    expect(accepted(await send({ email: 'a@b.co.jp' }))).toBe(true)
  })
})

describe('FEAT-0003 誤りの知らせ（REQ-0003-03）', () => {
  it('AC-0003-25 誤りが複数あるときは、項目ごとに知らせ、受け付けない', async () => {
    const w = await send({ name: '', email: 'abc' })
    expect(errors(w)).toEqual([
      { field: 'name', text: NAME_REQUIRED },
      { field: 'email', text: MAIL_FORM },
    ])
    expect(accepted(w)).toBe(false)
    expect(w.find('[data-testid="contact-reply-by"]').exists()).toBe(false)
  })
})

describe('FEAT-0003 受け付けと返信の目安（REQ-0003-04）', () => {
  it('AC-0003-26 2026-12-14（月）受付→2026 年 12 月 19 日', async () => {
    const w = await send({ now: '2026-12-14T10:00' })
    expect(w.get('[data-testid="contact-done"]').text()).toContain('受け付けました')
    expect(replyOf(w)).toEqual({ text: '2026 年 12 月 19 日', date: '2026-12-19' })
  })
  it('AC-0003-27 2026-12-28（月）受付→2027 年 1 月 6 日', async () => {
    expect(replyOf(await send({ now: '2026-12-28T10:00' }))).toEqual({ text: '2027 年 1 月 6 日', date: '2027-01-06' })
  })
  it('AC-0003-28 2026-12-15（火・定休日）23:30 受付→2026 年 12 月 19 日', async () => {
    expect(replyOf(await send({ now: '2026-12-15T23:30' }))).toEqual({ text: '2026 年 12 月 19 日', date: '2026-12-19' })
    expect(replyBy({ year: 2026, month: 12, day: 15 })).toEqual({ year: 2026, month: 12, day: 19 })
    // 休みの日（12-15 火、12-16 第 3 水曜）は数えない：12-14（月）受付でも 12-19（12-17 が 1 日目）
    expect(replyBy({ year: 2026, month: 12, day: 14 })).toEqual({ year: 2026, month: 12, day: 19 })
  })
  it('AC-0003-29 端末の時差が UTC でも、受付日は日本時間の暦の日', async () => {
    // 端末の時差が UTC であることは vite.config.ts の TZ で作る。ローカルの日付は 12/14、日本時間では 12/15
    expect(new Date('2026-12-14T15:30:00Z').getDate()).toBe(14)
    vi.useFakeTimers()
    vi.setSystemTime(new Date('2026-12-14T15:30:00Z'))
    const w = await send({}, '/contact')
    expect(replyOf(w)).toEqual({ text: '2026 年 12 月 19 日', date: '2026-12-19' })
    // 受付日が日本時間の暦の日であることを直接確かめる
    expect(toJapanDate(new Date('2026-12-14T15:30:00Z'))).toEqual({ year: 2026, month: 12, day: 15 })
    // 日付をまたぐと目安が変わる日：UTC の 12-17 15:30 は日本時間の 12-18（木）。受付日 12-18 なら目安は 12-21、12-17 と取り違えると 12-20
    vi.setSystemTime(new Date('2026-12-17T15:30:00Z'))
    expect(replyOf(await send({}, '/contact'))).toEqual({ text: '2026 年 12 月 21 日', date: '2026-12-21' })
  })
  it('AC-0003-30 受け付けたあとは入力欄が空になり、送るボタンが使えない', async () => {
    const w = await send({ now: '2026-12-14T10:00' })
    expect((w.get('[data-testid="contact-name"]').element as HTMLInputElement).value).toBe('')
    expect((w.get('[data-testid="contact-email"]').element as HTMLInputElement).value).toBe('')
    expect((w.get('[data-testid="contact-message"]').element as HTMLTextAreaElement).value).toBe('')
    expect(w.get('[data-testid="contact-submit"]').attributes('disabled')).toBeDefined()
  })
})
