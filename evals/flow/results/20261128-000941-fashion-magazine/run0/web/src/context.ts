import type { InjectionKey } from 'vue'
import type { Article } from './domain/article'

export const articlesKey: InjectionKey<readonly Article[]> = Symbol('articles')
