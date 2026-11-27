import { computed, ref, watch } from 'vue'
import type { CartLine, Product } from './types'
import { findProduct } from './products'
import { checkAdd, limitFor } from './rules'

const KEY = 'orbit-supply-cart'

function load(): CartLine[] {
  let data: unknown
  try {
    data = JSON.parse(localStorage.getItem(KEY) ?? '[]')
  } catch {
    return []
  }
  if (!Array.isArray(data)) return []
  const merged: CartLine[] = []
  for (const x of data) {
    if (!x || typeof x.productId !== 'string' || typeof x.size !== 'string') continue
    const product = findProduct(x.productId)
    if (!product || !(x.size in product.stock)) continue
    if (!Number.isInteger(x.qty) || x.qty < 1) continue
    const limit = limitFor(product, x.size)
    const found = merged.find((l) => l.productId === x.productId && l.size === x.size)
    if (found) found.qty = Math.min(found.qty + x.qty, limit)
    else if (limit > 0) merged.push({ productId: x.productId, size: x.size, qty: Math.min(x.qty, limit) })
  }
  return merged
}

const lines = ref<CartLine[]>(load())

watch(
  lines,
  (v) => {
    try {
      localStorage.setItem(KEY, JSON.stringify(v))
    } catch {
      /* 保存できなくても、画面の中では使える */
    }
  },
  { deep: true },
)

if (typeof window !== 'undefined') {
  // 別のタブでの変更を取り込む
  window.addEventListener('storage', (e) => {
    if (e.key === KEY) lines.value = load()
  })
}

const count = computed(() => lines.value.reduce((n, l) => n + l.qty, 0))

function qtyOf(productId: string, size: string): number {
  return lines.value.find((l) => l.productId === productId && l.size === size)?.qty ?? 0
}

/** 入れられたら null、だめなら理由を返す。 */
function add(product: Product, size: string, qty: number): string | null {
  const error = checkAdd(product, size, qty, qtyOf(product.id, size))
  if (error) return error
  const line = lines.value.find((l) => l.productId === product.id && l.size === size)
  if (line) line.qty += qty
  else lines.value.push({ productId: product.id, size, qty })
  return null
}

function increase(line: CartLine): string | null {
  const product = findProduct(line.productId)
  if (!product) return null
  const error = checkAdd(product, line.size, 1, line.qty)
  if (error) return error
  line.qty += 1
  return null
}

function decrease(line: CartLine) {
  if (line.qty > 1) line.qty -= 1
}

function remove(line: CartLine) {
  lines.value = lines.value.filter((l) => l !== line)
}

function clear() {
  lines.value = []
}

function reload() {
  lines.value = load()
}

export const cart = { lines, count, qtyOf, add, increase, decrease, remove, clear, reload }
