import { summarize, type Cart } from '../../cart/domain/cart'
import type { Money } from './money'

export interface CustomerInput {
  name: string
  postal: string
  address: string
  email: string
}

export interface Customer {
  name: string
  postal: string // ハイフンなしの 7 桁
  address: string
  email: string
}

export type CustomerField = keyof CustomerInput

export const NAME_MAX = 50
export const ADDRESS_MAX = 200

/** 受け付けた注文。保存はしない（受け付けは、画面に知らせるだけ）。 */
export interface Order {
  customer: Customer
  total: Money // お支払い合計（送料込み）
  status: 'accepted'
}

export type CustomerResult =
  | { ok: true; customer: Customer }
  | { ok: false; errors: Partial<Record<CustomerField, string>> }

export type PlaceResult =
  | { ok: true; order: Order; remainingCart: Cart }
  | { ok: false; errors: string[] }

const LABEL: Record<CustomerField, string> = {
  name: '氏名',
  postal: '郵便番号',
  address: '住所',
  email: 'メールアドレス',
}

const segmenter = typeof Intl !== 'undefined' && 'Segmenter' in Intl ? new Intl.Segmenter('ja', { granularity: 'grapheme' }) : null

/** 見た目の 1 文字（書記素）で数える。 */
function length(text: string): number {
  if (!segmenter) return Array.from(text).length
  return Array.from(segmenter.segment(text)).length
}

/** 入力の前後の空白（全角を含む）を取り除く。 */
const trim = (text: string) => text.replace(/^[\s　]+|[\s　]+$/g, '')

export function validateCustomer(input: CustomerInput): CustomerResult {
  const errors: Partial<Record<CustomerField, string>> = {}
  const value = {
    name: trim(input.name),
    postal: trim(input.postal),
    address: trim(input.address),
    email: trim(input.email),
  }
  for (const key of Object.keys(LABEL) as CustomerField[]) {
    if (value[key] === '') errors[key] = `${LABEL[key]}を入力してください。`
  }
  if (!errors.name && length(value.name) > NAME_MAX) {
    errors.name = `氏名は ${NAME_MAX} 字までで入力してください。`
  }
  if (!errors.address && length(value.address) > ADDRESS_MAX) {
    errors.address = `住所は ${ADDRESS_MAX} 字までで入力してください。`
  }
  if (!errors.postal && !/^[0-9]{3}-?[0-9]{4}$/.test(value.postal)) {
    errors.postal = '郵便番号は 7 桁の半角の数字で入力してください（例：150-0001）。'
  }
  if (!errors.email && !/^[^\s@]+@[^\s@]+$/.test(value.email)) {
    errors.email = 'メールアドレスの形が正しくありません（例：name@example.com）。'
  }
  if (Object.keys(errors).length > 0) return { ok: false, errors }
  return {
    ok: true,
    customer: { ...value, postal: value.postal.replace('-', '') },
  }
}

/**
 * 注文を受け付ける。
 * quotedTotal は、カートで見せていたお支払い合計。あれば、それで受け付ける（受け付けるまでの間にセールが切り替わっても変えない）。
 * 無ければ（カートを開いていないとき）、受け付けるときの日時（now）で計算する。
 */
export function placeOrder(input: CustomerInput, cart: Cart, now: string, quotedTotal?: Money | null): PlaceResult {
  const checked = validateCustomer(input)
  const errors: string[] = checked.ok ? [] : Object.values(checked.errors)
  const summary = summarize(cart, now)
  if (summary.empty) errors.unshift('カートに商品がありません。')
  if (errors.length > 0 || !checked.ok) return { ok: false, errors }
  const total = quotedTotal ?? summary.total
  return { ok: true, order: { customer: checked.customer, total, status: 'accepted' }, remainingCart: [] }
}
