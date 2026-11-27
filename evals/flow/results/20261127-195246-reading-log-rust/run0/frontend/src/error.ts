// 画面に出す、できなかった操作の知らせ。成功した操作のあとは消す。
import { ref } from 'vue'
import { ApiError } from './api'

export const errorMessage = ref('')

export function clearError(): void {
  errorMessage.value = ''
}

export function showError(e: unknown): void {
  errorMessage.value = e instanceof ApiError ? e.message : '操作できませんでした。しばらくしてから、もう一度お試しください'
}
