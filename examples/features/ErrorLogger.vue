<script setup lang="ts">
import { onErrorCaptured } from "vue";
import { seen } from "./probe";

// Sees what passes, and lets it go on up.
onErrorCaptured(() => {
  seen.value++;
});
</script>

<template>
  <slot />
</template>
