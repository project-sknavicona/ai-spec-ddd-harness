import { request } from './api'

export interface Book {
  id: number
  title: string
  author: string
  isbn: string | null
}

export interface NewBook {
  title: string
  author: string
  isbn?: string
}

export const listBooks = () => request<Book[]>('GET', '/api/books')
export const createBook = (book: NewBook) => request<Book>('POST', '/api/books', book)
export const getBook = (id: number) => request<Book>('GET', `/api/books/${id}`)
export const deleteBook = (id: number) => request<void>('DELETE', `/api/books/${id}`)
