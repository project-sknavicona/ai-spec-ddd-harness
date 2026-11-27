<script setup lang="ts">
import { ref } from 'vue'
import { api, errorText, type Reading } from '../api'

const props = defineProps<{ reading: Reading }>()
const emit = defineEmits<{ (e: 'changed'): void; (e: 'error', message: string): void }>()

const finishDate = ref('')
const noteText = ref('')

async function finish() {
  emit('error', '')
  try {
    await api.finishReading(props.reading.id, finishDate.value)
    finishDate.value = ''
    emit('changed')
  } catch (e) {
    emit('error', errorText(e))
  }
}

async function addNote() {
  emit('error', '')
  if (!noteText.value.trim()) {
    emit('error', '学んだことを入れてください')
    return
  }
  try {
    await api.addNote(props.reading.id, noteText.value)
    noteText.value = ''
    emit('changed')
  } catch (e) {
    emit('error', errorText(e))
  }
}
</script>

<template>
  <li data-testid="reading-item">
    <div>
      読み始めた日：{{ reading.started }}／読み終えた日：{{ reading.finished ?? 'まだ' }}
    </div>
    <div v-if="reading.finished === null">
      <label>読み終えた日 <input type="date" v-model="finishDate" data-testid="reading-finish-date" /></label>
      <button type="button" data-testid="reading-finish-submit" @click="finish">読み終えた</button>
    </div>
    <ul>
      <li v-for="n in reading.notes" :key="n.id" data-testid="note-item">{{ n.text }}</li>
    </ul>
    <div>
      <label>学んだこと <input v-model="noteText" data-testid="note-text" /></label>
      <button type="button" data-testid="note-submit" @click="addNote">記録する</button>
    </div>
  </li>
</template>
