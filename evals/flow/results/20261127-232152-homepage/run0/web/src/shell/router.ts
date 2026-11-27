import { createRouter, createWebHistory } from 'vue-router'
import ProductsPage from '../products/ProductsPage.vue'
import ContactPage from '../contact/ContactPage.vue'
import HomePage from '../shop/HomePage.vue'
import ShopPage from '../shop/ShopPage.vue'

export const routes = [
  { path: '/', component: HomePage },
  { path: '/products', component: ProductsPage },
  { path: '/shop', component: ShopPage },
  { path: '/contact', component: ContactPage },
]

export function createAppRouter(history = createWebHistory()) {
  return createRouter({ history, routes })
}
