// 画面の道筋と、各画面へ「今」の日時を渡す配線。各コンテキストの画面は、ここで束ねる
import type { RouteLocationNormalized, RouteRecordRaw } from 'vue-router'
import { currentInstant } from './app/clock'
import HomeView from './shop/HomeView.vue'
import ShopView from './shop/ShopView.vue'
import ContactView from './inquiry/ContactView.vue'
import ProductsView from './catalog/ProductsView.vue'

export function appRoutes(devMode: boolean = import.meta.env.DEV): RouteRecordRaw[] {
  const instant = (route: RouteLocationNormalized) => ({ instant: currentInstant(route.query.now, devMode) })
  return [
    { path: '/', component: HomeView, props: instant },
    { path: '/products', component: ProductsView, props: instant },
    { path: '/shop', component: ShopView, props: instant },
    { path: '/contact', component: ContactView, props: instant },
  ]
}
