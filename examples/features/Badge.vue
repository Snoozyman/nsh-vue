<script setup lang="ts">
import { Text, View } from "nsh";
import { computed } from "vue";

// Vue 3.5's destructured props: each name reads its prop where it is used,
// so `summary` follows `count`; `tone` is `color` here.
const { label, count = 0, tone: color = "muted" } = defineProps<{ label: string; count?: number; tone?: string }>();
const summary = computed(() => `${label}: ${count}`);
</script>

<template>
  <View style="padding: 6px; border-radius: 6px" :class="color === 'primary' ? 'bg-primary' : 'bg-muted'">
    <Text :class="color === 'primary' ? 'text-primary-foreground' : ''">{{ summary }} ({{ color }})</Text>
  </View>
</template>
