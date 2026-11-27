// 日本時間の日時（YYYY-MM-DDTHH:mm）
export type Instant = string

// 営業日の暦：店（shop）から受け取る。営業日かどうかだけを知る
export interface BusinessCalendar {
  isBusinessDay(y: number, m: number, d: number): boolean
}

// 返信の目安：YYYY-MM-DD
export type ReplyBy = string

const BUSINESS_DAYS = 3

const pad = (n: number) => String(n).padStart(2, '0')

// 受け付けた日（日時の日付）の翌営業日を 1 営業日目として数えた、3 営業日目の日付。
// 休みの日や営業時間外に受け付けても、受け付けた日から数える
export function replyBy(received: Instant, calendar: BusinessCalendar): ReplyBy {
  const [y, m, d] = received.slice(0, 10).split('-').map(Number)
  const day = new Date(Date.UTC(y, m - 1, d))
  let counted = 0
  while (counted < BUSINESS_DAYS) {
    day.setUTCDate(day.getUTCDate() + 1)
    if (calendar.isBusinessDay(day.getUTCFullYear(), day.getUTCMonth() + 1, day.getUTCDate())) counted++
  }
  return `${day.getUTCFullYear()}-${pad(day.getUTCMonth() + 1)}-${pad(day.getUTCDate())}`
}

// 「12月19日（土）」の書き方
export function formatDate(date: string): string {
  const [y, m, d] = date.split('-').map(Number)
  const w = '日月火水木金土'[new Date(Date.UTC(y, m - 1, d)).getUTCDay()]
  return `${m}月${d}日（${w}）`
}

export type InquiryForm = { name: string; email: string; message: string }
export type FormError = { field: keyof InquiryForm; text: string }

const MAX = { name: 50, email: 254, message: 1000 }
const EMAIL_FORM = /^[^@\s]+@[^@\s]+\.[^@\s]+$/
// 見た目の 1 文字を 1 字と数える（絵文字や結合文字も 1 字）
const segmenter = new Intl.Segmenter('ja', { granularity: 'grapheme' })
const length = (s: string) => [...segmenter.segment(s)].length

// 3 つとも必須（前後の空白を除く）。名前 50 字・メールアドレス 254 字・メッセージ 1000 字まで
export function validate(form: InquiryForm): FormError[] {
  const name = form.name.trim()
  const email = form.email.trim()
  const message = form.message.trim()
  const errors: FormError[] = []
  if (!name) errors.push({ field: 'name', text: 'お名前を入力してください' })
  else if (length(name) > MAX.name) errors.push({ field: 'name', text: 'お名前は 50 字以内で入力してください' })
  if (!email) errors.push({ field: 'email', text: 'メールアドレスを入力してください' })
  else if (length(email) > MAX.email) errors.push({ field: 'email', text: 'メールアドレスは 254 字以内で入力してください' })
  else if (!EMAIL_FORM.test(email)) errors.push({ field: 'email', text: 'メールアドレスの形が正しくありません' })
  if (!message) errors.push({ field: 'message', text: 'お問い合わせ内容を入力してください' })
  else if (length(message) > MAX.message) errors.push({ field: 'message', text: 'お問い合わせ内容は 1000 字以内で入力してください' })
  return errors
}

// 受け付けた問い合わせ。送る先は後で決める（今は画面の中で受け付けるだけ）
export class Inquiry {
  constructor(readonly form: InquiryForm, readonly receivedAt: Instant, calendar: BusinessCalendar) {
    this.replyBy = replyBy(receivedAt, calendar)
  }
  readonly replyBy: ReplyBy
}
