<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import { formatYen } from '../format'
import { useBookDetail } from '../composables/useBookDetail'

const route = useRoute()
const bookId = computed(() => Number(route.params.id))
const { book, message, purchase, startedDate, finishDates, noteTexts, submitPurchase, submitReading, submitFinish, submitNote, remove } =
  useBookDetail(bookId)
</script>

<template>
  <p v-if="message" role="alert">{{ message }}</p>
  <template v-if="book">
    <h1>{{ book.title }}</h1>
    <p>{{ book.author }}</p>
    <p v-if="book.isbn">ISBN {{ book.isbn }}</p>
    <button type="button" data-testid="delete" @click="remove">削除</button>

    <section>
      <h2>買った記録</h2>
      <ul>
        <li v-for="p in book.purchases" :key="p.id" data-testid="purchase-item">
          {{ p.date }} {{ p.place }} {{ formatYen(p.price) }}
        </li>
      </ul>
      <form data-testid="purchase-form" @submit.prevent="submitPurchase">
        <label>買った日 <input v-model="purchase.date" name="date" type="date" /></label>
        <label>買った場所 <input v-model="purchase.place" name="place" type="text" /></label>
        <label>金額 <input v-model="purchase.price" name="price" type="number" /></label>
        <button type="submit">買った記録を追加</button>
      </form>
    </section>

    <section>
      <h2>読んだ記録</h2>
      <ul>
        <li v-for="r in book.readings" :key="r.id" :data-testid="`reading-${r.id}`">
          <p>
            {{ r.started }} 〜
            <template v-if="r.finished">{{ r.finished }}</template>
            <template v-else>読書中</template>
          </p>
          <ul>
            <li v-for="n in r.notes" :key="n.id">{{ n.text }}</li>
          </ul>
          <form v-if="!r.finished" data-testid="finish-form" @submit.prevent="submitFinish(r.id)">
            <label>読み終えた日 <input v-model="finishDates[r.id]" name="finished" type="date" /></label>
            <button type="submit">読み終えた</button>
          </form>
          <form data-testid="note-form" @submit.prevent="submitNote(r.id)">
            <label>学んだこと <input v-model="noteTexts[r.id]" name="text" type="text" /></label>
            <button type="submit">学んだことを追加</button>
          </form>
        </li>
      </ul>
      <form data-testid="reading-form" @submit.prevent="submitReading">
        <label>読み始めた日 <input v-model="startedDate" name="started" type="date" /></label>
        <button type="submit">読んだ記録を追加</button>
      </form>
    </section>
  </template>
</template>
