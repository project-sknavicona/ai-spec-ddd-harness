<script setup lang="ts">
import { computed } from 'vue'

const props = defineProps<{ name: string; seed: number; small?: boolean; soldOut?: boolean }>()
// 写真が無い間の、無地の面。商品ごとに色を少しずつ変える。
const tones = [
  ['#e7e0d3', '#cfc4b0'],
  ['#dfe3dc', '#bcc6bb'],
  ['#e9dcd2', '#d2b9a6'],
  ['#dcdfe6', '#b9c0cf'],
  ['#e6e2d6', '#c9c2a8'],
  ['#e3dad9', '#c7b4b3'],
]
const tone = computed(() => tones[props.seed % tones.length])
const initial = computed(() => Array.from(props.name)[0] ?? '')
</script>

<template>
  <div
    class="art"
    :class="{ small, dim: soldOut }"
    :style="{ background: `linear-gradient(160deg, ${tone[0]}, ${tone[1]})` }"
    aria-hidden="true"
  >
    <span class="art-initial">{{ initial }}</span>
    <span class="art-ring"></span>
    <span v-if="soldOut" class="art-soldout">SOLD OUT</span>
  </div>
</template>
