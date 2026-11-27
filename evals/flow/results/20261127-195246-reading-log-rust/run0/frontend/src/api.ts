// バックエンドの JSON の API を呼ぶ。失敗は、日本語の文を持つ ApiError にする。

export class ApiError extends Error {
  status: number
  constructor(status: number, message: string) {
    super(message)
    this.status = status
  }
}

const CONNECTION_FAILED = 'サーバーに接続できませんでした。しばらくしてから、もう一度お試しください'

function fallbackMessage(status: number): string {
  if (status === 404) return '見つかりませんでした'
  if (status === 409) return '今の状態では、この操作はできません'
  if (status === 400) return '入力に誤りがあります'
  return '操作できませんでした。しばらくしてから、もう一度お試しください'
}

export function hasJapanese(text: string): boolean {
  return /[぀-ヿ一-鿿]/.test(text)
}

export async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
  let response: Response
  try {
    response = await fetch(path, {
      method,
      headers: body === undefined ? undefined : { 'Content-Type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
  } catch {
    throw new ApiError(0, CONNECTION_FAILED)
  }
  const text = await response.text()
  if (!response.ok) {
    let message = ''
    try {
      const parsed = JSON.parse(text) as { error?: unknown }
      if (typeof parsed.error === 'string') message = parsed.error
    } catch {
      // 本文が JSON でないときは、状態に合った日本語の文にする
    }
    throw new ApiError(response.status, hasJapanese(message) ? message : fallbackMessage(response.status))
  }
  return (text === '' ? undefined : JSON.parse(text)) as T
}
