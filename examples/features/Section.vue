<script setup lang="ts">
import { Text, View } from "nsh";

defineProps<{ title: string; caption?: string }>();
</script>

<!-- One feature's demo: a card with its title, what it shows, and the demo. -->
<template>
  <View class="gap-3 rounded-lg border border-border bg-card p-4 text-card-foreground">
    <View class="gap-1">
      <Text class="text-base font-semibold">{{ title }}</Text>
      <Text v-if="caption" class="text-sm text-muted-foreground">{{ caption }}</Text>
    </View>
    <slot />
  </View>
</template>
