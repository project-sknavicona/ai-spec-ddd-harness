import { describe, it, expect } from 'vitest'
import { validateInquiry } from './inquiry'
import { replyByDate, formatReplyBy } from './reply'

const ok = { name: '山田', email: 'a@example.com', message: '予約はできますか' }

describe('返信の目安日（ReplyByDate）', () => {
  it('AC-0002-01 12-14（月）に受け付けると 12-19（土）', () => {
    expect(replyByDate('2026-12-14', [])).toBe('2026-12-19')
    expect(formatReplyBy('2026-12-19')).toBe('2026年12月19日（土）')
  })

  it('AC-0002-02 休みの日・営業時間外・年末年始をまたぐ受付でも、翌営業日から数えて 3 営業日目', () => {
    expect(replyByDate('2026-12-15', [])).toBe('2026-12-19') // 火曜（休み）に受け付け
    // 時刻は関数に渡さない（時刻に関わらない）。画面側のテストで 18:30 を確かめる
    expect(replyByDate('2026-12-29', [])).toBe('2027-01-06')
  })

  it('AC-0002-10 臨時休業を足すと、返信の目安日も動く', () => {
    expect(replyByDate('2026-12-14', ['2026-12-17'])).toBe('2026-12-20')
  })
})

describe('入力の検査', () => {
  it('AC-0002-03 空（空白だけ）の項目ごとに誤りが出る', () => {
    expect(validateInquiry({ name: '', email: 'a@example.com', message: 'x' })).toEqual(['お名前を入力してください'])
    expect(validateInquiry({ name: 'x', email: '  ', message: 'x' })).toEqual(['メールアドレスを入力してください'])
    expect(validateInquiry({ name: 'x', email: 'a@example.com', message: ' \n ' })).toEqual(['お問い合わせ内容を入力してください'])
  })

  it('AC-0002-04 メールアドレスに @ の前後が無い形は受け付けない', () => {
    for (const email of ['abc', 'a@', '@b']) {
      expect(validateInquiry({ ...ok, email }), email).toEqual(['メールアドレスの形が正しくありません'])
    }
    expect(validateInquiry(ok)).toEqual([])
    expect(validateInquiry({ ...ok, email: 'a@b' })).toEqual([])
  })

  it('AC-0002-05 本文は 1000 字まで（改行も 1 字）', () => {
    expect(validateInquiry({ ...ok, message: 'あ'.repeat(1000) })).toEqual([])
    expect(validateInquiry({ ...ok, message: 'あ'.repeat(1001) })).toEqual(['お問い合わせ内容は 1000 字までです'])
    expect(validateInquiry({ ...ok, message: 'あ\n'.repeat(500) })).toEqual([])
    expect(validateInquiry({ ...ok, message: 'あ'.repeat(1000) + '\n' })).toEqual(['お問い合わせ内容は 1000 字までです'])
    expect(validateInquiry({ ...ok, message: 'あ'.repeat(999) + '\n' })).toEqual([])
    expect(validateInquiry({ ...ok, message: '😀'.repeat(1000) })).toEqual([])
  })

  it('AC-0002-06 名前は 50 字まで', () => {
    expect(validateInquiry({ ...ok, name: 'あ'.repeat(50) })).toEqual([])
    expect(validateInquiry({ ...ok, name: 'あ'.repeat(51) })).toEqual(['お名前は 50 字までです'])
  })

  it('AC-0002-07 誤りが複数あれば、まとめて並べる', () => {
    expect(validateInquiry({ ...ok, name: '', email: 'abc' })).toEqual([
      'お名前を入力してください',
      'メールアドレスの形が正しくありません',
    ])
  })
})
