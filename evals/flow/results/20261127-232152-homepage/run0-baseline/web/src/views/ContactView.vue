<script setup lang="ts">
import { ref } from 'vue'
import { useNow } from '../composables/useNow'
import { MESSAGE_MAX, validateContact } from '../lib/contact'
import { formatFullDate, replyByDate, toIsoDate, type YMD } from '../lib/calendar'

const now = useNow()
const name = ref('')
const email = ref('')
const message = ref('')
const errors = ref<string[]>([])
const replyBy = ref<YMD | null>(null)

function submit() {
  errors.value = validateContact({ name: name.value, email: email.value, message: message.value })
  if (errors.value.length > 0) return
  // 送り先は未定のため、ここでは受け付けるだけ（どこにも送らない）
  replyBy.value = replyByDate(now.value)
}

function reset() {
  name.value = ''
  email.value = ''
  message.value = ''
  errors.value = []
  replyBy.value = null
}
</script>

<template>
  <h1 class="page-title">お問い合わせ</h1>

  <section v-if="replyBy" class="card done" data-testid="contact-done" role="status">
    <h2>お問い合わせを受け付けました</h2>
    <p>
      返信は
      <strong
        class="reply-by"
        data-testid="contact-reply-by"
        :data-date="toIsoDate(replyBy)"
        >{{ formatFullDate(replyBy) }}</strong
      >
      までを目安にお送りします。
    </p>
    <p class="small">休業日（定休日・年末年始）は日数に数えていません。</p>
    <button type="button" class="btn secondary" @click="reset">新しいお問い合わせを書く</button>
  </section>

  <form v-else class="card form" novalidate @submit.prevent="submit">
    <p class="note">お名前・メールアドレス・内容は、すべて必須です。</p>

    <div v-if="errors.length" class="errors" data-testid="error-message" role="alert">
      <p>入力内容をご確認ください。</p>
      <ul>
        <li v-for="e in errors" :key="e">{{ e }}</li>
      </ul>
    </div>

    <label class="field">
      <span>お名前</span>
      <input v-model="name" data-testid="contact-name" type="text" autocomplete="name" />
    </label>
    <label class="field">
      <span>メールアドレス</span>
      <input v-model="email" data-testid="contact-email" type="email" autocomplete="email" inputmode="email" />
    </label>
    <label class="field">
      <span>お問い合わせ内容<small>（{{ MESSAGE_MAX.toLocaleString('en-US') }}字まで）</small></span>
      <textarea v-model="message" data-testid="contact-message" rows="7"></textarea>
    </label>

    <button type="submit" class="btn" data-testid="contact-submit">送信する</button>
  </form>
</template>
