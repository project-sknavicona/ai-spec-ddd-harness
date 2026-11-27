import { flushPromises, mount, type VueWrapper } from '@vue/test-utils'
import { createMemoryHistory } from 'vue-router'
import App from '../App.vue'
import { makeRouter } from '../router'

export interface Screen {
  wrapper: VueWrapper
  byId: (id: string) => ReturnType<VueWrapper['find']>
  allById: (id: string) => ReturnType<VueWrapper['findAll']>
}

export async function openScreen(path: string): Promise<Screen> {
  const router = makeRouter(createMemoryHistory())
  router.push(path)
  await router.isReady()
  const wrapper = mount(App, { global: { plugins: [router] } })
  await flushPromises()
  return {
    wrapper,
    byId: (id) => wrapper.find(`[data-testid="${id}"]`),
    allById: (id) => wrapper.findAll(`[data-testid="${id}"]`),
  }
}
