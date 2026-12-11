<script setup lang="ts">
import { Text } from "nsh";

const props = defineProps<{ when: string }>();
if (props.when === "setup") throw new Error("broken in setup");

function fail(): string {
  throw new Error("broken in render");
}
</script>

<template>
  <Text v-if="when === 'render'">{{ fail() }}</Text>
  <Text v-else>Not broken</Text>
</template>
