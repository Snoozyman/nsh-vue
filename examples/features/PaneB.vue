<script setup lang="ts">
import { Text, View } from "nsh";
import { panes } from "./probe";

defineProps<{ label: string }>();
panes.value++;
</script>

<template>
  <View class="rounded-md bg-muted p-3"><Text>Pane B: {{ label }}</Text></View>
</template>
