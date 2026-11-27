import { ref } from 'vue'

/** 画面の上に出す、誤りや、できなかった操作の知らせ。空なら出さない。 */
export const errorMessage = ref('')

export function showError(message: string) {
  errorMessage.value = message
}

export function clearError() {
  errorMessage.value = ''
}
