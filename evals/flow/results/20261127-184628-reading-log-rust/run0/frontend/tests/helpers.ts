import { mount, flushPromises, type VueWrapper } from '@vue/test-utils'
import { createMemoryHistory } from 'vue-router'
import { vi } from 'vitest'
import App from '../src/App.vue'
import { makeRouter } from '../src/router'

export type Handler = (method: string, path: string, body: any) => { status: number; body?: unknown } | undefined

/** fetch を差し替え、呼ばれた要求を記録する。handler が undefined を返したら 404。 */
export function mockApi(handler: Handler) {
  const calls: { method: string; path: string; body: any }[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn(async (path: string, init?: RequestInit) => {
      const method = init?.method ?? 'GET'
      const body = init?.body ? JSON.parse(init.body as string) : undefined
      calls.push({ method, path, body })
      const r = handler(method, path, body) ?? { status: 404, body: { error: '見つかりません' } }
      const text = r.body === undefined ? '' : JSON.stringify(r.body)
      return { ok: r.status < 400, status: r.status, text: async () => text } as unknown as Response
    }),
  )
  return calls
}

export async function mountApp(path: string): Promise<{ wrapper: VueWrapper; router: ReturnType<typeof makeRouter> }> {
  const router = makeRouter(createMemoryHistory())
  router.push(path)
  await router.isReady()
  const wrapper = mount(App, { global: { plugins: [router] }, attachTo: document.body })
  await flushPromises()
  return { wrapper, router }
}

export const tid = (w: VueWrapper, id: string) => w.find(`[data-testid="${id}"]`)
export const tids = (w: VueWrapper, id: string) => w.findAll(`[data-testid="${id}"]`)
export async function type(w: VueWrapper, id: string, value: string | number) {
  await tid(w, id).setValue(value)
}
export async function click(w: VueWrapper, id: string) {
  await tid(w, id).trigger('click')
  await flushPromises()
}
