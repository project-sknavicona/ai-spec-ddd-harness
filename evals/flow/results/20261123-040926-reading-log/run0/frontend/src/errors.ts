// API の失敗と、画面に出す日本語の文言。

export class ApiError extends Error {
  readonly status: number
  constructor(status: number) {
    super(`API が ${status} を返しました`)
    this.status = status
  }
}

export const MSG_NETWORK = '通信に失敗しました。もう一度お試しください'
export const MSG_INPUT = '入力を確かめてください'
export const MSG_TITLE_AUTHOR = '題名と著者を入れてください'
export const MSG_HAS_RECORDS = '記録のある本は削除できません'
export const MSG_ALREADY_FINISHED = 'すでに読み終えた日が入っています'
export const MSG_NOT_REFRESHED = '記録しました。表示を更新できませんでした。画面を開き直してください'
export const MSG_YEAR = '年を 4 桁で入れてください'
export const MSG_EMPTY = '本がまだありません'

// errorMessage は、失敗を画面の文言にする。400 は入力の誤り、409 は操作ごとの文言（overrides）、それ以外は通信の失敗。
export function errorMessage(e: unknown, overrides: Partial<Record<number, string>> = {}): string {
  if (e instanceof ApiError) {
    if (overrides[e.status]) return overrides[e.status] as string
    if (e.status === 400) return MSG_INPUT
  }
  return MSG_NETWORK
}
