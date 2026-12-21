<script setup lang="ts">
import { Text } from "nsh";
import { inject } from "vue";
import SlowGreeting from "./SlowGreeting.vue";

// Async itself, with an async component in its template: the Suspense above
// waits for both.
await new Promise((resolve) => setTimeout(resolve, 100));
// A rejected await: the catch is still the component's, so inject works there.
let caught = "nothing";
try {
  await Promise.reject(new Error("offline"));
} catch (error) {
  caught = `${(error as Error).message} in ${inject("suspense-where", "nowhere")}`;
}
</script>

<template>
  <SlowGreeting name="Linus" :delay="700" />
  <Text>Caught: {{ caught }}</Text>
</template>
