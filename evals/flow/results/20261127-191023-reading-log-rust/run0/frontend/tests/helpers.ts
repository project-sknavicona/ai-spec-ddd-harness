import { vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import App from '../src/App.vue'
import { createAppRouter } from '../src/router'
import { createMemoryHistory } from 'vue-router'

export type Call = { method: string; path: string; body: any }
export type Handler = (call: Call) => { status: number; body?: any } | undefined

/** fetch を差し替え、与えた関数で API の応答を作る。 */
export function fakeApi(handler: Handler) {
  const calls: Call[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn(async (path: string, init?: RequestInit) => {
      const call: Call = {
        method: init?.method ?? 'GET',
        path,
        body: init?.body ? JSON.parse(String(init.body)) : undefined,
      }
      calls.push(call)
      const r = handler(call) ?? { status: 404, body: { error: '見つかりません' } }
      return {
        ok: r.status >= 200 && r.status < 300,
        status: r.status,
        text: async () => (r.body === undefined ? '' : JSON.stringify(r.body)),
      } as Response
    }),
  )
  return calls
}

export async function open(path: string) {
  const router = createAppRouter(createMemoryHistory())
  router.push(path)
  await router.isReady()
  const wrapper = mount(App, { global: { plugins: [router] }, attachTo: document.body })
  await flushPromises()
  return { wrapper, router }
}

export const tid = (id: string) => `[data-testid="${id}"]`
export { flushPromises }
