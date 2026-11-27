import { onMounted, reactive, ref, watch, type Ref } from 'vue'
import { useRouter } from 'vue-router'
import { addNote, addPurchase, addReading, ApiError, deleteBook, finishReading, getBook } from '../api/client'
import type { BookDetail } from '../api/types'
import { describeError, type Action } from '../messages'

const NEED_DATE = '日付を入れてください'
const NOT_FOUND = '本が見つかりません'

// 本の画面の状態と操作。並び順・状態の判断は API が持つので、画面は送って、読み直して、表示するだけ。
export function useBookDetail(bookId: Ref<number>) {
  const router = useRouter()
  const book = ref<BookDetail | null>(null)
  const message = ref('')

  // 入力欄の初期値は空（サーバーの時計や今日の日付を入れない）
  const purchase = reactive<{ date: string; place: string; price: string | number }>({ date: '', place: '', price: '' })
  const startedDate = ref('')
  const finishDates = reactive<Record<number, string>>({})
  const noteTexts = reactive<Record<number, string>>({})

  // 詳細を読み直す。keepMessage のときは、読み直しの失敗で直前の文言を上書きしない
  async function load(keepMessage = false) {
    if (!Number.isInteger(bookId.value) || bookId.value < 1) {
      book.value = null
      message.value = NOT_FOUND
      return
    }
    try {
      book.value = await getBook(bookId.value)
    } catch (err) {
      book.value = null
      if (!keepMessage) message.value = describeError(err, 'detail')
    }
  }

  onMounted(() => load())
  watch(bookId, () => load())

  // 操作を行い、成功したら詳細を読み直す。失敗したら、操作ごとの文言を示す（入力は消さない）
  async function run(action: Action, op: () => Promise<unknown>, onDone?: () => void) {
    try {
      await op()
    } catch (err) {
      message.value = describeError(err, action)
      // 読み終えた記録への入れ直し（409）は、今の状態を見せるために読み直す
      if (action === 'finish' && err instanceof ApiError && err.status === 409) await load(true)
      return
    }
    message.value = ''
    onDone?.()
    await load()
  }

  async function submitPurchase() {
    if (purchase.date === '') {
      message.value = NEED_DATE
      return
    }
    const raw = String(purchase.price)
    const price = raw === '' ? undefined : Number(raw)
    await run('purchase', () => addPurchase(bookId.value, purchase.date, purchase.place, price), () => {
      purchase.date = ''
      purchase.place = ''
      purchase.price = ''
    })
  }

  async function submitReading() {
    if (startedDate.value === '') {
      message.value = NEED_DATE
      return
    }
    await run('reading', () => addReading(bookId.value, startedDate.value), () => {
      startedDate.value = ''
    })
  }

  async function submitFinish(readingId: number) {
    const finished = finishDates[readingId] ?? ''
    if (finished === '') {
      message.value = NEED_DATE
      return
    }
    await run('finish', () => finishReading(readingId, finished), () => {
      delete finishDates[readingId]
    })
  }

  async function submitNote(readingId: number) {
    await run('note', () => addNote(readingId, noteTexts[readingId] ?? ''), () => {
      delete noteTexts[readingId]
    })
  }

  async function remove() {
    try {
      await deleteBook(bookId.value)
    } catch (err) {
      message.value = describeError(err, 'delete')
      return
    }
    await router.push('/')
  }

  return { book, message, purchase, startedDate, finishDates, noteTexts, submitPurchase, submitReading, submitFinish, submitNote, remove }
}
