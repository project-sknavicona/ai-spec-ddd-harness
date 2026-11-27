<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { RouterLink, useRoute } from 'vue-router'
import { nowOverride } from '../shell/clock'
import { formatDate, isoDate, replyBy, validateInquiry, type Field, type FieldError, type ReplyBy } from './domain/inquiry'
import { toJapanDate } from './domain/japan-time'

const route = useRoute()
const name = ref('')
const email = ref('')
const message = ref('')
const errors = ref<FieldError[]>([])
const done = ref<ReplyBy | null>(null)
const doneBox = ref<HTMLElement | null>(null)
const messageLength = computed(() => Array.from(message.value).length)

const errorOf = (f: Field) => computed(() => errors.value.filter((e) => e.field === f))
const nameErrors = errorOf('name')
const emailErrors = errorOf('email')
const messageErrors = errorOf('message')

function submit() {
  if (done.value) return
  const result = validateInquiry({ name: name.value, email: email.value, message: message.value })
  errors.value = result.errors
  if (!result.value) {
    // 最初の誤りの欄へ、フォーカスを移す
    const first = result.errors[0].field
    void nextTick(() => document.getElementById(`contact-${first}`)?.focus?.())
    return
  }
  // 送り先は未定：いまは、画面で受け付けるところまで
  const received = toJapanDate(nowOverride(route.query) ?? new Date())
  done.value = replyBy(received)
  name.value = ''
  email.value = ''
  message.value = ''
  // スマートフォンでは、送るボタンの位置から知らせが見えないので、知らせの場所まで動かす
  void nextTick(() => doneBox.value?.scrollIntoView?.({ block: 'center', behavior: 'smooth' }))
}
</script>

<template>
  <section class="contact">
    <header class="page-head">
      <h1>お問い合わせ</h1>
      <p class="lead">ご質問やご相談を、お気軽にお送りください。</p>
    </header>

    <div v-if="done" ref="doneBox" class="done" data-testid="contact-done" role="status">
      <p class="done-title">受け付けました</p>
      <p class="done-reply">返信の目安は、<strong class="nowrap" data-testid="contact-reply-by" :data-date="isoDate(done)">{{ formatDate(done) }}</strong>です。</p>
      <p class="done-note">ご入力いただいた内容は、画面から消してあります。お急ぎの方は、<RouterLink :to="{ path: '/shop', query: route.query }">店舗案内</RouterLink>の電話番号へどうぞ。</p>
    </div>

    <form class="form" novalidate @submit.prevent="submit">
      <div class="field">
        <label for="contact-name">お名前<span class="req">必須</span></label>
        <input id="contact-name" v-model="name" data-testid="contact-name" type="text" autocomplete="name" placeholder="例：山田 花子" :aria-invalid="nameErrors.length > 0" :disabled="!!done" />
        <p v-for="e in nameErrors" :key="e.message" class="error" data-testid="error-message" data-field="name">{{ e.message }}</p>
      </div>
      <div class="field">
        <label for="contact-email">メールアドレス<span class="req">必須</span></label>
        <input id="contact-email" v-model="email" data-testid="contact-email" type="text" inputmode="email" autocomplete="email" autocapitalize="off" spellcheck="false" placeholder="例：hanako@example.jp" :aria-invalid="emailErrors.length > 0" :disabled="!!done" />
        <p v-for="e in emailErrors" :key="e.message" class="error" data-testid="error-message" data-field="email">{{ e.message }}</p>
      </div>
      <div class="field">
        <label for="contact-message">お問い合わせ内容<span class="req">必須</span></label>
        <textarea id="contact-message" v-model="message" data-testid="contact-message" rows="7" :aria-invalid="messageErrors.length > 0" :disabled="!!done"></textarea>
        <p v-for="e in messageErrors" :key="e.message" class="error" data-testid="error-message" data-field="message">{{ e.message }}</p>
        <p class="hint"><span>1,000 字まで</span><span class="count" :class="{ over: messageLength > 1000 }">{{ messageLength.toLocaleString('en-US') }} / 1,000</span></p>
      </div>
      <button class="submit" type="submit" data-testid="contact-submit" :disabled="!!done">この内容で送る</button>
    </form>
  </section>
</template>

<style scoped>
.page-head { margin-bottom: 1.5rem; padding: 1.4rem 1.2rem; border-radius: 16px; background: linear-gradient(135deg, #f6e3bd, #fbefd6); }
h1 { margin: 0; font-family: var(--font-serif); font-size: 1.8rem; color: var(--brown); }
.lead { margin: .5rem 0 0; color: var(--ink-soft); text-wrap: balance; }
.page-head, .form, .done { max-width: 640px; margin-left: auto; margin-right: auto; }
.form { display: grid; gap: 1.25rem; max-width: 640px; margin: 0 auto; padding: 1.4rem 1.3rem; border-radius: 16px; background: var(--card); border: 1px solid var(--line); box-shadow: 0 2px 0 rgb(90 58 36 / 6%); }
.field { display: grid; gap: .4rem; }
label { font-weight: 700; color: var(--brown); }
.req { margin-left: .5rem; padding: .05rem .5rem; border-radius: 999px; background: var(--accent); color: #fff; font-size: .75rem; font-weight: 700; vertical-align: middle; }
input, textarea { width: 100%; padding: .75rem .9rem; border: 1.5px solid #cdb994; border-radius: 10px; background: #fff; color: var(--ink); font: inherit; font-size: 1rem; min-height: 44px; }
input:focus-visible, textarea:focus-visible { outline: 3px solid #e3b57a; outline-offset: 1px; border-color: var(--accent); }
input:disabled, textarea:disabled, .submit:disabled { background: #efe7d8; color: #8a7a68; cursor: not-allowed; }
.error { margin: 0; color: #a02c1a; font-size: .95rem; font-weight: 700; }
.error::before { content: ''; display: inline-block; width: .6em; height: .6em; margin-right: .45em; border-radius: 50%; background: #a02c1a; }
.hint { margin: .15rem 0 0; display: flex; justify-content: space-between; gap: 1rem; color: var(--ink-soft); font-size: .85rem; }
.count { font-variant-numeric: tabular-nums; white-space: nowrap; flex: 0 0 auto; }
.count.over { color: #a02c1a; font-weight: 700; }
.nowrap { white-space: nowrap; }
.done-note { margin: .5rem 0 0; font-size: .95rem; color: var(--ink-soft); }
.done-note a { color: var(--accent); font-weight: 700; }
[aria-invalid='true'] { border-color: #a02c1a; background: #fff6f4; }
.submit { width: 100%; max-width: 360px; justify-self: start; min-height: 48px; padding: 0 2.5rem; border: 0; border-radius: 999px; background: var(--accent); color: #fff; font: inherit; font-size: 1.05rem; font-weight: 700; cursor: pointer; }
.submit:hover:not(:disabled) { background: #9c5416; }
.submit:focus-visible { outline: 3px solid #e3b57a; outline-offset: 2px; }
.done { max-width: 640px; margin: 0 auto 1.25rem; padding: 1.1rem 1.3rem; border-radius: 16px; background: #f1f7ec; border: 2px solid #5c8a4a; }
.done-title { margin: 0; font-family: var(--font-serif); font-size: 1.4rem; font-weight: 700; color: #3f6b30; }
.done-reply { margin: .35rem 0 0; }
.done-reply strong { font-size: 1.15rem; color: var(--brown); }
</style>
