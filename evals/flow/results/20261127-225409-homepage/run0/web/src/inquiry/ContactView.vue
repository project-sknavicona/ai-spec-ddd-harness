<script setup lang="ts">
import { computed, reactive, ref } from 'vue'
import { BusinessCalendar } from '../shop/shop'
import { formatDate, Inquiry, validate, type FormError } from './inquiry'

// 画面が「今」とみなす日本時間の日時は、画面の共通部分（app）が決めて、渡してくる
const props = defineProps<{ instant: string }>()

const form = reactive({ name: '', email: '', message: '' })
const errors = ref<FormError[]>([])
const accepted = ref<Inquiry | null>(null)
const bad = (field: FormError['field']) => errors.value.some((e) => e.field === field)
const replyText = computed(() => (accepted.value ? formatDate(accepted.value.replyBy) : ''))

function submit() {
  if (accepted.value) return
  errors.value = validate(form)
  if (errors.value.length > 0) return
  // 送る先は後で決める。今は、画面の中で受け付けたことを見せるところまで
  accepted.value = new Inquiry({ ...form }, props.instant, new BusinessCalendar())
}
</script>

<template>
  <main class="contact">
    <h1 class="page-title">お問い合わせ</h1>

    <form class="contact-form" novalidate @submit.prevent="submit">
      <div v-if="errors.length > 0" class="error-box" role="alert" data-testid="error-message">
        <p v-for="e in errors" :key="e.field + e.text">{{ e.text }}</p>
      </div>

      <label class="field">
        <span>お名前</span>
        <input v-model="form.name" type="text" autocomplete="name" :disabled="accepted !== null" :class="{ invalid: bad('name') }" data-testid="contact-name" />
      </label>
      <label class="field">
        <span>メールアドレス</span>
        <input v-model="form.email" type="email" autocomplete="email" inputmode="email" :disabled="accepted !== null" :class="{ invalid: bad('email') }" data-testid="contact-email" />
      </label>
      <label class="field">
        <span>お問い合わせ内容</span>
        <textarea v-model="form.message" rows="6" :disabled="accepted !== null" :class="{ invalid: bad('message') }" data-testid="contact-message"></textarea>
      </label>

      <button type="button" class="submit" :disabled="accepted !== null" data-testid="contact-submit" @click="submit">送る</button>
    </form>

    <section v-if="accepted" class="done-card" aria-live="polite" data-testid="contact-done">
      <p class="done-title">お問い合わせを受け付けました。</p>
      <p>
        返信は、
        <strong data-testid="contact-reply-by" :data-date="accepted.replyBy">{{ replyText }}</strong>
        までを目安にお送りします。
      </p>
    </section>
  </main>
</template>
