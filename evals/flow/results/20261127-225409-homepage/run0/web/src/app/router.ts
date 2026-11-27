import { createRouter, createWebHistory, type RouteRecordRaw } from 'vue-router'

export function makeRouter(routes: RouteRecordRaw[]) {
  return createRouter({ history: createWebHistory(), routes })
}
