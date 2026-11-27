import type { Article } from './domain/article'
import raw from '../content/articles.json'

export const articles: Article[] = raw as Article[]
