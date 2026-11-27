import { describe, expect, it } from 'vitest'
import { emailProblem, validateContact } from './contact'

describe('emailProblem', () => {
  it.each(['a@example.com', 'taro.yamada+bread@mail.example.co.jp'])('%s は受け付ける', (e) => {
    expect(emailProblem(e)).toBeNull()
  })
  it.each(['', 'abc', 'a@', '@b.com', 'a@b', 'a b@c.com', 'a@@b.com', 'a@b..com', 'a@.com', '山田@example.com'])(
    '%j は誤り',
    (e) => {
      expect(emailProblem(e)).not.toBeNull()
    },
  )
})

describe('validateContact', () => {
  const ok = { name: '山田', email: 'a@example.com', message: 'こんにちは' }
  it('正しい入力は誤りなし', () => expect(validateContact(ok)).toEqual([]))
  it('空白だけは未入力', () => {
    expect(validateContact({ name: ' ', email: ' ', message: '　' })).toHaveLength(3)
  })
  it('本文は 1,000 字まで', () => {
    expect(validateContact({ ...ok, message: 'あ'.repeat(1000) })).toEqual([])
    expect(validateContact({ ...ok, message: 'あ'.repeat(1001) })).toHaveLength(1)
  })
  it('サロゲートペアも 1 字と数える', () => {
    expect(validateContact({ ...ok, message: '𠮷'.repeat(1000) })).toEqual([])
  })
})
