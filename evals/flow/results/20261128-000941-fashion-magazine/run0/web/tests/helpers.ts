import { mount, flushPromises } from '@vue/test-utils'
import { createMemoryHistory } from 'vue-router'
import App from '../src/App.vue'
import { createAppRouter } from '../src/router'
import type { Article } from '../src/domain/article'
import { articles as realArticles } from '../src/data'

export const NOW = '2026-12-10T12:00'

export function make(partial: Partial<Article> & { id: string }): Article {
  return {
    title: partial.id,
    category: 'fashion',
    published_at: '2026-12-01T07:00',
    lead: `${partial.id} のリード文`,
    body: ['一段落目。', '二段落目。'],
    credits: { photographer: '山本 光', stylist: '佐々木 結' },
    items: [],
    ...partial,
  }
}

export async function open(url: string, articles: readonly Article[] = realArticles) {
  const router = createAppRouter(createMemoryHistory())
  router.push(url)
  await router.isReady()
  const wrapper = mount(App, { props: { articles }, global: { plugins: [router] } })
  await flushPromises()
  return { wrapper, router }
}

export const ids = (wrapper: ReturnType<typeof mount>, testid = 'article-card') =>
  wrapper.findAll(`[data-testid="${testid}"]`).map((w) => w.find('[data-testid="article-card-title"]').text())
