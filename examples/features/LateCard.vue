<script setup lang="ts">
import { Text, View } from "nsh";

defineProps<{ label: string }>();
</script>

<!-- Loaded by defineAsyncComponent when the Lifecycle card first shows it. -->
<template>
  <View class="rounded-md bg-muted p-3"><Text>Late card: {{ label }}</Text></View>
</template>
