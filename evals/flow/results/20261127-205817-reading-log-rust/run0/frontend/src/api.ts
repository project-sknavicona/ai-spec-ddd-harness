// バックエンドの JSON の API を呼ぶ。誤りは日本語の文にして投げる。
import { ref } from 'vue'

export class ApiError extends Error {}

/** 画面の上に出す、入力の誤りやできなかった操作の知らせ。空なら出さない。 */
export const errorMessage = ref('')

export async function api<T = unknown>(method: string, path: string, body?: unknown): Promise<T> {
  let res: Response
  try {
    res = await fetch(path, {
      method,
      headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
  } catch {
    throw new ApiError('サーバーに接続できません')
  }
  // 画面の開発用サーバーが仲介するとき、バックエンドに届かない失敗は 502・503・504 で返る。
  if ([502, 503, 504].includes(res.status)) throw new ApiError('サーバーに接続できません')
  if (res.status >= 500) throw new ApiError('サーバーでエラーが起きました')
  const text = res.status === 204 ? '' : await res.text()
  if (!res.ok) {
    let message = ''
    try {
      message = JSON.parse(text).error ?? ''
    } catch {
      /* 本文が JSON でない */
    }
    throw new ApiError(message || '操作できませんでした')
  }
  return (text ? JSON.parse(text) : undefined) as T
}

/** 操作を行い、誤りは errorMessage に出す。成功したら知らせを消す。 */
export async function run<T>(action: () => Promise<T>): Promise<{ ok: true; value: T } | { ok: false }> {
  try {
    const value = await action()
    errorMessage.value = ''
    return { ok: true, value }
  } catch (e) {
    errorMessage.value = e instanceof Error ? e.message : '操作できませんでした'
    return { ok: false }
  }
}
