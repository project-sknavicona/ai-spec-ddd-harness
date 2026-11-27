import { ref } from 'vue'

/** 画面に出す「誤り・できなかった操作」の知らせ。画面を移ると消える。 */
export const errors = ref<string[]>([])

export function setError(message: string | string[]) {
  errors.value = Array.isArray(message) ? message : [message]
}

export function clearError() {
  errors.value = []
}
