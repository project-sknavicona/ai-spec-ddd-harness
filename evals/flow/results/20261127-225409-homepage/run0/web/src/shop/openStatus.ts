import { Shop, type Instant, type OpenStatus } from './shop'

export type { OpenStatus }

export function openStatusAt(instant: Instant): OpenStatus {
  return new Shop().openStatusAt(instant)
}
