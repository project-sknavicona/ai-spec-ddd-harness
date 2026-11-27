<script setup lang="ts">
import { ref } from 'vue'
import type { Jst } from '../../storefront/domain/jst'
import type { BusinessCalendar } from '../../storefront/domain/status'
import defaultCalendar from '../../../content/business-calendar.json'
import { validateInquiry } from '../domain/inquiry'
import { replyByDate, formatReplyBy } from '../domain/reply'

// now は、日時そのものか、送信した時点で呼ぶ関数（受付日を送信した時点の日時にする）
const props = withDefaults(defineProps<{ now: Jst | (() => Jst); calendar?: BusinessCalendar }>(), {
  calendar: () => defaultCalendar,
})

const name = ref('')
const email = ref('')
const message = ref('')
const errors = ref<string[]>([])
const replyBy = ref<string | null>(null)

// まだどこにも送らない。受け付けたことを画面で見せるところまで。
function submit() {
  errors.value = validateInquiry({ name: name.value, email: email.value, message: message.value })
  if (errors.value.length > 0) {
    replyBy.value = null
    return
  }
  replyBy.value = replyByDate((typeof props.now === 'function' ? props.now() : props.now).date, props.calendar.closedExtra)
  name.value = ''
  email.value = ''
  message.value = ''
}
</script>

<template>
  <main class="contact">
    <h1>お問い合わせ</h1>
    <form novalidate @submit.prevent="submit">
      <label>お名前<input v-model="name" data-testid="contact-name" type="text" autocomplete="name" /></label>
      <label>メールアドレス<input v-model="email" data-testid="contact-email" type="email" autocomplete="email" /></label>
      <label>お問い合わせ内容<textarea v-model="message" data-testid="contact-message" rows="6"></textarea></label>
      <ul v-if="errors.length > 0" data-testid="error-message" role="alert">
        <li v-for="e in errors" :key="e">{{ e }}</li>
      </ul>
      <button type="submit" data-testid="contact-submit">送る</button>
    </form>
    <section v-if="replyBy" data-testid="contact-done" role="status">
      <p>お問い合わせを受け付けました。</p>
      <p>
        <span data-testid="contact-reply-by" :data-date="replyBy">{{ formatReplyBy(replyBy) }}</span>までにご返信します。
      </p>
    </section>
  </main>
</template>
