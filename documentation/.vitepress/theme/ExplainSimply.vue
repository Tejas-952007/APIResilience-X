<script setup lang="ts">
import { ref } from "vue";

defineProps<{
  title: string;
  simple: string;
  why: string;
}>();

const open = ref(false);
</script>

<template>
  <div class="arx-explain-box">
    <div class="arx-explain-head">
      <span class="arx-explain-title">{{ title }}</span>
      <button
        type="button"
        class="arx-explain-btn"
        :aria-expanded="open"
        @click="open = !open"
      >
        {{ open ? "Hide Simple Explanation" : "Explain Simply" }}
      </button>
    </div>
    <div class="arx-explain-technical">
      <slot />
    </div>
    <div v-if="open" class="arx-explain-simple" role="note">
      <div><strong>In plain English:</strong> {{ simple }}</div>
      <div style="margin-top: 6px"><strong>Why it matters:</strong> {{ why }}</div>
    </div>
  </div>
</template>
