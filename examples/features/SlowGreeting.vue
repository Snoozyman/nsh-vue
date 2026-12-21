<script setup lang="ts">
import { Text } from "nsh";
import { inject, onMounted, ref } from "vue";

const { name, delay = 300 } = defineProps<{ name: string; delay?: number }>();

// The setup waits here; the <Suspense> above shows its fallback meanwhile.
const greeting = await new Promise<string>((resolve) => setTimeout(() => resolve(`Hello, ${name}`), delay));
// After the await, the setup still has its component: inject and onMounted work.
const where = inject("suspense-where", "nowhere");
const mounted = ref(false);
onMounted(() => (mounted.value = true));
</script>

<template>
  <Text>{{ greeting }} from {{ where }}{{ mounted ? ", mounted" : "" }}</Text>
</template>
