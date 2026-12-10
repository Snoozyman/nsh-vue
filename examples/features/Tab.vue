<script setup lang="ts">
import { Text } from "nsh";
import { inject } from "vue";
import { tabsKey } from "./keys";

defineProps<{ title: string }>();
const parent = inject(tabsKey, "none");
</script>

<template>
  <Text>{{ title }} in {{ parent }}</Text>
</template>
