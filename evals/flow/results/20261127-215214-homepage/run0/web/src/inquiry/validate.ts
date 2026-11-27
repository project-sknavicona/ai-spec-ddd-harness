export interface InquiryInput {
  name: string
  email: string
  message: string
}

const BLANK = /^\s*$/ // \s は全角空白も含む
const EMAIL = /^[^\s@]+@[^\s@]+\.[^\s@]+$/

/** 誤りの知らせ（どの項目がどう悪いか）を、項目の順に返す。誤りが無ければ空。 */
export function validateInquiry({ name, email, message }: InquiryInput): string[] {
  const errors: string[] = []
  if (BLANK.test(name)) errors.push('お名前を入力してください。')
  if (BLANK.test(email)) errors.push('メールアドレスを入力してください。')
  else if (!EMAIL.test(email.trim())) {
    errors.push('メールアドレスの形が正しくありません。例：komugi@example.com')
  }
  if (BLANK.test(message)) errors.push('お問い合わせの内容を入力してください。')
  return errors
}
