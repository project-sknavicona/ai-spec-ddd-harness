export const MESSAGE_MAX = 1000

export interface ContactInput {
  name: string
  email: string
  message: string
}

export interface ContactError {
  field: keyof ContactInput
  message: string
}

const EMAIL = /^[^\s@]+@[^\s@.]+(\.[^\s@.]+)+$/

export function countChars(s: string): number {
  return Array.from(s).length
}

export function validateContact(input: ContactInput): ContactError[] {
  const errors: ContactError[] = []
  if (!input.name.trim()) {
    errors.push({ field: 'name', message: 'お名前を入力してください。' })
  }
  const email = input.email.trim()
  if (!email) {
    errors.push({ field: 'email', message: 'メールアドレスを入力してください。' })
  } else if (!EMAIL.test(email)) {
    errors.push({
      field: 'email',
      message: 'メールアドレスの形が正しくありません。「example@mail.com」のように入力してください。',
    })
  }
  if (!input.message.trim()) {
    errors.push({ field: 'message', message: 'お問い合わせ内容を入力してください。' })
  } else if (countChars(input.message) > MESSAGE_MAX) {
    errors.push({
      field: 'message',
      message: `お問い合わせ内容は ${MESSAGE_MAX.toLocaleString('ja-JP')} 字以内で入力してください（現在 ${countChars(input.message).toLocaleString('ja-JP')} 字）。`,
    })
  }
  return errors
}
