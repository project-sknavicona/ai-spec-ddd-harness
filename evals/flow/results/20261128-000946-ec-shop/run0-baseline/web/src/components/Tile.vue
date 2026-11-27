<script setup lang="ts">
defineProps<{ index: number; label?: string }>()
</script>

<template>
  <div class="tile" :class="index % 2 === 0 ? 'light' : 'dark'" aria-hidden="true">
    <span class="tile-no">{{ String(index + 1).padStart(2, '0') }}</span>
    <span v-if="label" class="tile-label">{{ label }}</span>
  </div>
</template>
