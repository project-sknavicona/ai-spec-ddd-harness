export const MESSAGE_MAX = 1000

export interface ContactInput {
  name: string
  email: string
  message: string
}

/** 明らかにおかしい形を弾く。完全な RFC 検証はしない。 */
export function emailProblem(raw: string): string | null {
  const email = raw.trim()
  if (email === '') return 'メールアドレスを入力してください。'
  if (/\s/.test(email)) return 'メールアドレスに空白が入っています。'
  const at = email.split('@').length - 1
  if (at === 0) return 'メールアドレスに「@」がありません。'
  if (at > 1) return 'メールアドレスに「@」が 2 つ以上あります。'
  const [local, domain] = email.split('@')
  if (local === '') return 'メールアドレスの「@」の前が空です。'
  if (domain === '') return 'メールアドレスの「@」の後が空です。'
  if (!domain.includes('.')) return 'メールアドレスの「@」の後に「.」（ドット）がありません。'
  if (/^\.|\.$|\.\./.test(local) || /^[.-]|[.-]$|\.\./.test(domain) || domain.split('.').some((s) => s === '')) {
    return 'メールアドレスの「.」の位置が正しくありません。'
  }
  if (!/^[A-Za-z0-9.!#$%&'*+/=?^_`{|}~-]+$/.test(local) || !/^[A-Za-z0-9.-]+$/.test(domain)) {
    return 'メールアドレスに使えない文字が含まれています。半角で入力してください。'
  }
  return null
}

/** 誤りの知らせ（日本語）の一覧。空なら問題なし。 */
export function validateContact(input: ContactInput): string[] {
  const errors: string[] = []
  if (input.name.trim() === '') errors.push('お名前を入力してください。')
  const e = emailProblem(input.email)
  if (e) errors.push(e)
  const message = input.message.trim()
  if (message === '') {
    errors.push('お問い合わせ内容を入力してください。')
  } else {
    const length = [...message].length
    if (length > MESSAGE_MAX) {
      errors.push(`お問い合わせ内容は ${MESSAGE_MAX.toLocaleString('en-US')} 字までです（現在 ${length} 字）。`)
    }
  }
  return errors
}
