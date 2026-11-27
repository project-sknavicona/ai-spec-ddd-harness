<script setup lang="ts">
import { reactive, ref } from 'vue'
import { addNote, addReading, deleteReading, finishReading, type Reading } from '../records'
import { formatDate } from '../format'
import { clearError, showError } from '../error'

const props = defineProps<{ bookId: number; readings: Reading[] }>()
const emit = defineEmits<{ changed: [] }>()

const started = ref('')
const finished = ref('')
const finishDates = reactive<Record<number, string>>({})
const noteTexts = reactive<Record<number, string>>({})

async function run(action: () => Promise<unknown>, after: () => void = () => {}) {
  try {
    await action()
    clearError()
    after()
    emit('changed')
  } catch (e) {
    showError(e)
  }
}

const submit = () =>
  run(
    () => addReading(props.bookId, { started: started.value, ...(finished.value ? { finished: finished.value } : {}) }),
    () => {
      started.value = ''
      finished.value = ''
    },
  )

const finish = (reading: Reading) =>
  run(
    () => finishReading(reading.id, finishDates[reading.id] ?? ''),
    () => delete finishDates[reading.id],
  )

const note = (reading: Reading) =>
  run(
    () => addNote(reading.id, noteTexts[reading.id] ?? ''),
    () => delete noteTexts[reading.id],
  )

async function remove(reading: Reading) {
  if (!window.confirm('この読んだ記録を消します。学んだことも一緒に消えます。よろしいですか？')) return
  await run(() => deleteReading(reading.id))
}
</script>

<template>
  <section class="card">
    <h3 class="section-title">読んだ記録</h3>
    <p v-if="readings.length === 0" class="empty" data-testid="reading-empty">読んだ記録は、まだありません。</p>
    <ul v-else class="list">
      <li v-for="reading in readings" :key="reading.id" class="reading" data-testid="reading-item">
        <div class="reading-head">
          <span class="item-title">
            {{ formatDate(reading.started) }} から
            {{ reading.finished ? formatDate(reading.finished) + ' まで' : '（読み終えていません）' }}
          </span>
          <button type="button" class="button danger small" data-testid="reading-delete" @click="remove(reading)">
            消す
          </button>
        </div>

        <form v-if="!reading.finished" class="inline-form" @submit.prevent="finish(reading)">
          <label class="field">
            <span>読み終えた日</span>
            <input v-model="finishDates[reading.id]" type="date" data-testid="reading-finish-date" />
          </label>
          <button type="submit" class="button primary" data-testid="reading-finish-submit">読み終えた日を記録する</button>
        </form>

        <ul class="notes">
          <li v-for="n in reading.notes" :key="n.id" class="note" data-testid="note-item">{{ n.text }}</li>
        </ul>
        <form class="inline-form" @submit.prevent="note(reading)">
          <label class="field">
            <span>学んだこと</span>
            <input v-model="noteTexts[reading.id]" type="text" data-testid="note-text" />
          </label>
          <button type="submit" class="button" data-testid="note-submit">学んだことを記録する</button>
        </form>
      </li>
    </ul>

    <form class="form" @submit.prevent="submit">
      <label class="field">
        <span>読み始めた日</span>
        <input v-model="started" type="date" data-testid="reading-started" />
      </label>
      <label class="field">
        <span>読み終えた日（読み終えていなければ空のまま）</span>
        <input v-model="finished" type="date" data-testid="reading-finished" />
      </label>
      <button type="submit" class="button primary" data-testid="reading-submit">読んだ記録を記録する</button>
    </form>
  </section>
</template>
