import { ApiError } from './api/client'

// どの操作が失敗したか。同じ状態コードでも、操作によって言い方が違う。
export type Action = 'list' | 'register' | 'detail' | 'delete' | 'purchase' | 'reading' | 'finish' | 'note' | 'stats'

export const NETWORK = '通信に失敗しました。もう一度お試しください'
const UNKNOWN_4XX = '操作を完了できませんでした'

// API の失敗を、利用者に見せる日本語の文言にする。
export function describeError(err: unknown, action: Action): string {
  if (!(err instanceof ApiError)) return '画面の処理に失敗しました'
  if (err.status === 0 || err.status >= 500) return NETWORK
  const { status, code } = err
  switch (action) {
    case 'list':
      return '本の一覧を読み込めませんでした'
    case 'register':
      if (status === 400 && code === 'isbn_duplicate') return 'この ISBN の本はすでに登録されています'
      if (status === 400 && code === 'isbn_invalid') return 'ISBN が正しくありません'
      if (status === 400) return '入力を確かめてください'
      break
    case 'detail':
      if (status === 404) return '本が見つかりません'
      break
    case 'delete':
      if (status === 409) return '記録のある本は削除できません'
      if (status === 404) return '本が見つかりません'
      break
    case 'purchase':
    case 'reading':
      if (status === 400) return '入力を確かめてください'
      if (status === 404) return '本が見つかりません'
      break
    case 'finish':
      if (status === 400) return '入力を確かめてください'
      if (status === 404) return '記録が見つかりません'
      if (status === 409) return 'すでに読み終えています'
      break
    case 'note':
      if (status === 400) return '入力を確かめてください'
      if (status === 404) return '記録が見つかりません'
      break
    case 'stats':
      if (status === 400) return '年を 4 桁の数字で入れてください'
      break
  }
  return UNKNOWN_4XX
}
