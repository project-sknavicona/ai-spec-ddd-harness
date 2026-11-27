<script setup lang="ts">
import type { JstDateTime } from './jst'
import OpenStatus from './OpenStatus.vue'

defineProps<{ now: JstDateTime }>()
</script>

<template>
  <div class="home">
    <h1>こむぎ堂</h1>
    <OpenStatus :now="now" />
  </div>
</template>
