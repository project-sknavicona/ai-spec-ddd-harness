import { vi } from 'vitest'

export type Call = { method: string; url: string; body: unknown }
export type Reply = { status: number; json?: unknown } | 'network'
export type Handler = (call: Call) => Reply

// fetch を差し替えて、送られた呼び出しを記録する。テストだけが使う。
export function installFetch(handler: Handler): Call[] {
  const calls: Call[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const call: Call = {
        method: init?.method ?? 'GET',
        url: String(input),
        body: init?.body ? JSON.parse(String(init.body)) : undefined,
      }
      calls.push(call)
      const reply = handler(call)
      if (reply === 'network') throw new TypeError('network error')
      const hasBody = reply.json !== undefined
      return new Response(hasBody ? JSON.stringify(reply.json) : null, {
        status: reply.status,
        headers: hasBody ? { 'Content-Type': 'application/json' } : {},
      })
    }),
  )
  return calls
}
