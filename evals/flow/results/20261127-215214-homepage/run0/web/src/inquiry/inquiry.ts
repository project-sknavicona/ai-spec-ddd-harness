import { validateInquiry, type InquiryInput } from './validate'
import { replyBy, type DateYmd } from './replyBy'

/** イベント InquiryAccepted：受け付けた事実。中身は返信の目安だけで、入力の内容は持たない。 */
export interface InquiryAccepted {
  version: 1
  replyBy: DateYmd
}

export type AcceptResult =
  | { accepted: true; event: InquiryAccepted }
  | { accepted: false; errors: string[] }

/** 集約 Inquiry：draft のまま、誤りが無いときだけ accepted になる。保存もログ出力もしない（INV-0003）。 */
export class Inquiry {
  state: 'draft' | 'accepted' = 'draft'

  accept(input: InquiryInput, today: DateYmd): AcceptResult {
    const errors = validateInquiry(input)
    if (errors.length > 0) return { accepted: false, errors }
    this.state = 'accepted'
    return { accepted: true, event: { version: 1, replyBy: replyBy(today) } }
  }
}
