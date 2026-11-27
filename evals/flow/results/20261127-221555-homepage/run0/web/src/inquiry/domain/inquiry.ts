// 問い合わせ（Inquiry）。受け付けるのは、入力に誤りが無いときだけ。
export interface Inquiry {
  readonly name: string
  readonly email: string
  readonly message: string
}

export const NAME_MAX = 50
export const MESSAGE_MAX = 1000

// 字数は、入力のまま、見た目の 1 文字（サロゲートペアも 1 字、改行も空白も 1 字）で数える
const length = (s: string) => [...s].length
// 空かどうかは、空白だけも空と見る
const isBlank = (s: string) => s.trim() === ''

// メールアドレスは、@ を含み、@ の前後に 1 字以上あれば受け付ける
const looksLikeEmail = (s: string) => {
  const at = s.indexOf('@')
  return at > 0 && at < s.length - 1
}

// 誤りを日本語で返す（空なら、受け付けてよい）
export function validateInquiry(input: Inquiry): string[] {
  const errors: string[] = []
  if (isBlank(input.name)) errors.push('お名前を入力してください')
  else if (length(input.name) > NAME_MAX) errors.push(`お名前は ${NAME_MAX} 字までです`)

  const email = input.email.trim()
  if (isBlank(email)) errors.push('メールアドレスを入力してください')
  else if (!looksLikeEmail(email)) errors.push('メールアドレスの形が正しくありません')

  if (isBlank(input.message)) errors.push('お問い合わせ内容を入力してください')
  else if (length(input.message) > MESSAGE_MAX) errors.push(`お問い合わせ内容は ${MESSAGE_MAX} 字までです`)
  return errors
}
