<script setup lang="ts">
import { ref } from 'vue'
import { Inquiry } from './inquiry'
import { isoDate, japaneseDate, type DateYmd } from './replyBy'

const props = defineProps<{ now: DateYmd }>()

const name = ref('')
const email = ref('')
const message = ref('')
const errors = ref<string[]>([])
const reply = ref<DateYmd | null>(null)

/** 受け付けの規則（INV-0007・INV-0003）：誤りが無いときだけ受け付ける。どこにも送らず、保存もしない。 */
function submit() {
  const result = new Inquiry().accept(
    { name: name.value, email: email.value, message: message.value },
    { year: props.now.year, month: props.now.month, day: props.now.day },
  )
  if (!result.accepted) {
    errors.value = result.errors
    reply.value = null
    return
  }
  errors.value = []
  reply.value = result.event.replyBy
  name.value = ''
  email.value = ''
  message.value = ''
}
</script>

<template>
  <div class="contact">
    <h1>お問い合わせ</h1>
    <section v-if="reply" class="contact-done" data-testid="contact-done" role="status">
      <p>お問い合わせを受け付けました。</p>
      <p data-testid="contact-reply-by" :data-date="isoDate(reply)">
        返信は {{ japaneseDate(reply) }}までを目安にお送りします。
      </p>
    </section>
    <ul v-if="errors.length" class="contact-errors" data-testid="error-message" role="alert">
      <li v-for="e in errors" :key="e">{{ e }}</li>
    </ul>
    <form novalidate @submit.prevent="submit">
      <label>お名前
        <input v-model="name" type="text" autocomplete="name" data-testid="contact-name" />
      </label>
      <label>メールアドレス
        <input v-model="email" type="text" inputmode="email" autocomplete="email" data-testid="contact-email" />
      </label>
      <label>お問い合わせの内容
        <textarea v-model="message" rows="6" data-testid="contact-message"></textarea>
      </label>
      <button type="submit" data-testid="contact-submit">送る</button>
    </form>
  </div>
</template>
