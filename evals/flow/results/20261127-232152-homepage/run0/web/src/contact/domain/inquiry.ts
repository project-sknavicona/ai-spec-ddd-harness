import { isBusinessDay } from '../../shop/domain/business-calendar'
import type { JapanDate } from './japan-time'

/** 受付日：問い合わせを送った日（日本時間の暦の日）。営業日でなくてもよい。 */
export type ReceivedDate = JapanDate

/** 返信の目安：受付日の翌営業日を 1 日目と数えて 3 営業日目の日付。 */
export type ReplyBy = JapanDate

/** 問い合わせ（受け付けた入力）。前後の空白は取り除いてある。 */
export type Inquiry = { name: string; email: string; message: string }

export type Field = 'name' | 'email' | 'message'
export type FieldError = { field: Field; message: string }

export const NAME_MAX = 50
export const MESSAGE_MAX = 1000

export const MESSAGES = {
  nameRequired: 'お名前を入力してください',
  nameTooLong: `お名前は ${NAME_MAX} 字以内で入力してください`,
  emailRequired: 'メールアドレスを入力してください',
  emailForm: 'メールアドレスの形が正しくありません',
  messageRequired: 'お問い合わせ内容を入力してください',
  messageTooLong: `お問い合わせ内容は ${MESSAGE_MAX.toLocaleString('en-US')} 字以内で入力してください`,
} as const

/** 文字の数（絵文字などは 1 字と数える）。 */
const length = (s: string) => Array.from(s).length

/** 半角英数字と記号だけで、@ が 1 つ、左側に 1 字以上、右側は . で区切られた 1 字以上の部分が 2 つ以上。 */
export function isEmailForm(email: string): boolean {
  if (!/^[\x21-\x7E]+$/.test(email)) return false
  const at = email.split('@')
  if (at.length !== 2 || at[0].length === 0) return false
  const labels = at[1].split('.')
  return labels.length >= 2 && labels.every((l) => l.length > 0)
}

export function validateInquiry(input: Inquiry): { value?: Inquiry; errors: FieldError[] } {
  // JavaScript の trim は、全角の空白も取り除く
  const v: Inquiry = { name: input.name.trim(), email: input.email.trim(), message: input.message.trim() }
  const errors: FieldError[] = []
  if (v.name === '') errors.push({ field: 'name', message: MESSAGES.nameRequired })
  else if (length(v.name) > NAME_MAX) errors.push({ field: 'name', message: MESSAGES.nameTooLong })
  if (v.email === '') errors.push({ field: 'email', message: MESSAGES.emailRequired })
  else if (!isEmailForm(v.email)) errors.push({ field: 'email', message: MESSAGES.emailForm })
  if (v.message === '') errors.push({ field: 'message', message: MESSAGES.messageRequired })
  else if (length(v.message) > MESSAGE_MAX) errors.push({ field: 'message', message: MESSAGES.messageTooLong })
  return errors.length > 0 ? { errors } : { value: v, errors }
}

const addDays = (d: JapanDate, n: number): JapanDate => {
  const t = new Date(Date.UTC(d.year, d.month - 1, d.day + n))
  return { year: t.getUTCFullYear(), month: t.getUTCMonth() + 1, day: t.getUTCDate() }
}

// 営業日の決まりは、店舗のものをそのまま使う（変換しない）
const businessDay = (d: JapanDate) =>
  isBusinessDay({ ...d, hour: 0, minute: 0, weekday: new Date(Date.UTC(d.year, d.month - 1, d.day)).getUTCDay() })

/** 受付日の翌営業日を 1 日目と数えて 3 営業日目。受付日が休みでも、その翌営業日から数える。 */
export function replyBy(received: ReceivedDate): ReplyBy {
  let d = received
  let count = 0
  while (count < 3) {
    d = addDays(d, 1)
    if (businessDay(d)) count++
  }
  return d
}

export const formatDate = (d: JapanDate) => `${d.year} 年 ${d.month} 月 ${d.day} 日`
export const isoDate = (d: JapanDate) =>
  `${d.year}-${String(d.month).padStart(2, '0')}-${String(d.day).padStart(2, '0')}`
