export type OrderForm = { name: string; postal: string; address: string; email: string }

const normalize = (s: string) => s.normalize('NFKC').trim()

export function normalizePostal(s: string): string | null {
  const v = normalize(s)
  return /^\d{3}-?\d{4}$/.test(v) ? v.replace('-', '') : null
}

const EMAIL_RE = /^[^\s@]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)+$/

/** 誤りを日本語で返す（なければ空）。 */
export function validateOrder(f: OrderForm): string[] {
  const errors: string[] = []
  if (!normalize(f.name)) errors.push('お名前を入力してください。')

  if (!normalize(f.postal)) errors.push('郵便番号を入力してください。')
  else if (normalizePostal(f.postal) === null) {
    errors.push('郵便番号は 7 桁の数字で入力してください（例：123-4567）。')
  }

  if (!normalize(f.address)) errors.push('住所を入力してください。')

  const email = normalize(f.email)
  if (!email) errors.push('メールアドレスを入力してください。')
  else if (!EMAIL_RE.test(email)) {
    errors.push('メールアドレスの形式が正しくありません（例：name@example.com）。')
  }
  return errors
}
