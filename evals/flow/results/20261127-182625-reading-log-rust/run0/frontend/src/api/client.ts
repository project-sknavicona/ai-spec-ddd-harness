export interface Book {
  id: number
  title: string
  author: string
  isbn: string | null
}

export async function listBooks(): Promise<Book[]> {
  const res = await fetch('/api/books')
  if (!res.ok) throw new Error('一覧を取得できませんでした')
  return (await res.json()) as Book[]
}

export async function createBook(input: { title: string; author: string; isbn?: string }): Promise<Book> {
  const res = await fetch('/api/books', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  })
  if (res.status !== 201) throw new Error('登録できませんでした')
  return (await res.json()) as Book
}

export interface Purchase {
  id: number
  book_id: number
  date: string
  place: string
  price: number
}

export interface Note {
  id: number
  reading_id: number
  text: string
}

export interface Reading {
  id: number
  book_id: number
  started: string
  finished: string | null
  notes?: Note[]
}

export interface BookDetailData extends Book {
  purchases: Purchase[]
  readings: Reading[]
}

export async function getBook(id: number): Promise<BookDetailData> {
  const res = await fetch(`/api/books/${id}`)
  if (!res.ok) throw new Error('本を取得できませんでした')
  return (await res.json()) as BookDetailData
}

export async function addPurchase(
  bookId: number,
  input: { date: string; place: string; price: number },
): Promise<Purchase> {
  const res = await fetch(`/api/books/${bookId}/purchases`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  })
  if (res.status !== 201) throw new Error('記録できませんでした')
  return (await res.json()) as Purchase
}

export async function addReading(bookId: number, input: { started: string; finished?: string }): Promise<Reading> {
  const res = await fetch(`/api/books/${bookId}/readings`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(input),
  })
  if (res.status !== 201) throw new Error('記録できませんでした')
  return { ...((await res.json()) as Reading), notes: [] }
}

export async function addNote(readingId: number, text: string): Promise<Note> {
  const res = await fetch(`/api/readings/${readingId}/notes`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ text }),
  })
  if (res.status !== 201) throw new Error('記録できませんでした')
  return (await res.json()) as Note
}

export interface YearlySummary {
  year: number
  books_finished: number
  readings_finished: number
  spent: number
}

export async function getYearly(year: number): Promise<YearlySummary> {
  const res = await fetch(`/api/stats/yearly?year=${year}`)
  if (!res.ok) throw new Error('集計を取得できませんでした')
  return (await res.json()) as YearlySummary
}
