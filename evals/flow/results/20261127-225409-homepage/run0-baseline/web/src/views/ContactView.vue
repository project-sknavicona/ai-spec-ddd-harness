<script setup lang="ts">
import { computed, ref } from 'vue'
import { useNow } from '../composables/useNow'
import { countChars, MESSAGE_MAX, validateContact, type ContactError } from '../lib/contact'
import { formatJaDate, toIsoDate, type JstDate } from '../lib/jst'
import { replyByDate } from '../lib/shop'

const now = useNow()
const name = ref('')
const email = ref('')
const message = ref('')
const errors = ref<ContactError[]>([])
const replyBy = ref<JstDate | null>(null)

const invalid = (field: ContactError['field']) => errors.value.some((e) => e.field === field)
const length = computed(() => countChars(message.value))

function submit() {
  const found = validateContact({ name: name.value, email: email.value, message: message.value })
  errors.value = found
  if (found.length) {
    replyBy.value = null
    return
  }
  // 送り先は未定。ここでは受け付けた表示までを行う。
  replyBy.value = replyByDate(now.value)
  name.value = ''
  email.value = ''
  message.value = ''
}
</script>

<template>
  <section class="card">
    <h1>お問い合わせ</h1>
    <p class="note">ご質問やご注文のご相談など、お気軽にどうぞ。すべての項目が必須です。</p>

    <div v-if="replyBy" class="notice done" role="status" data-testid="contact-done">
      <p><strong>お問い合わせを受け付けました。</strong></p>
      <p>
        返信は
        <strong data-testid="contact-reply-by" :data-date="toIsoDate(replyBy)">{{ formatJaDate(replyBy) }}</strong>
        ごろまでにお送りします。
      </p>
    </div>

    <div v-if="errors.length" class="notice error" role="alert" data-testid="error-message">
      <p><strong>入力内容を確認してください。</strong></p>
      <ul>
        <li v-for="e in errors" :key="e.field">{{ e.message }}</li>
      </ul>
    </div>

    <form novalidate @submit.prevent="submit">
      <label class="field">
        <span>お名前</span>
        <input v-model="name" type="text" autocomplete="name" data-testid="contact-name" :aria-invalid="invalid('name')" />
      </label>
      <label class="field">
        <span>メールアドレス</span>
        <input
          v-model="email"
          type="email"
          autocomplete="email"
          inputmode="email"
          data-testid="contact-email"
          :aria-invalid="invalid('email')"
        />
      </label>
      <label class="field">
        <span>お問い合わせ内容</span>
        <textarea v-model="message" rows="7" data-testid="contact-message" :aria-invalid="invalid('message')" />
        <small :class="{ over: length > MESSAGE_MAX }">{{ length.toLocaleString('ja-JP') }} / {{ MESSAGE_MAX.toLocaleString('ja-JP') }} 字</small>
      </label>
      <button class="button" type="submit" data-testid="contact-submit">送信する</button>
    </form>
  </section>
</template>
