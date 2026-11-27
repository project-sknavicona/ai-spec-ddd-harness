import { request } from './api'
import type { Book } from './books'

export interface Purchase {
  id: number
  book_id: number
  date: string
  place: string | null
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
  notes: Note[]
}

export interface BookDetail extends Book {
  purchases: Purchase[]
  readings: Reading[]
}

export const getBookDetail = (id: number) => request<BookDetail>('GET', `/api/books/${id}`)

export const addPurchase = (bookId: number, body: { date: string; place?: string; price?: number }) =>
  request<Purchase>('POST', `/api/books/${bookId}/purchases`, body)

export const addReading = (bookId: number, body: { started: string; finished?: string }) =>
  request<Reading>('POST', `/api/books/${bookId}/readings`, body)

export const finishReading = (readingId: number, finished: string) =>
  request<Reading>('PATCH', `/api/readings/${readingId}`, { finished })

export const addNote = (readingId: number, text: string) =>
  request<Note>('POST', `/api/readings/${readingId}/notes`, { text })

export const deletePurchase = (id: number) => request<void>('DELETE', `/api/purchases/${id}`)
export const deleteReading = (id: number) => request<void>('DELETE', `/api/readings/${id}`)
