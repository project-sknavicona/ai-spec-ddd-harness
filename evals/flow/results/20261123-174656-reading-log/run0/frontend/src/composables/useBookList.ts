import { onMounted, ref } from 'vue'
import { listBooks, registerBook } from '../api/client'
import type { Book } from '../api/types'
import { describeError } from '../messages'

// 本の一覧画面の状態と操作。並び順は API が決めるので、登録のあとは一覧を読み直す。
export function useBookList() {
  const books = ref<Book[]>([])
  const title = ref('')
  const author = ref('')
  const isbn = ref('')
  const messages = ref<string[]>([])

  async function reload() {
    try {
      books.value = await listBooks()
    } catch (err) {
      messages.value = [describeError(err, 'list')]
    }
  }

  onMounted(reload)

  async function register() {
    // 空かどうかだけを見る。空白・長さ・ISBN の形は API の 400 に任せる
    const missing: string[] = []
    if (title.value === '') missing.push('題名を入れてください')
    if (author.value === '') missing.push('著者を入れてください')
    if (missing.length > 0) {
      messages.value = missing
      return
    }
    try {
      await registerBook(title.value, author.value, isbn.value)
    } catch (err) {
      // 失敗したときは、入力を消さない
      messages.value = [describeError(err, 'register')]
      return
    }
    title.value = ''
    author.value = ''
    isbn.value = ''
    messages.value = []
    await reload()
  }

  return { books, title, author, isbn, messages, register }
}
