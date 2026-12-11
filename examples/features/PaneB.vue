<script setup lang="ts">
import { Text } from "nsh";
import { panes } from "./probe";

defineProps<{ label: string }>();
panes.value++;
</script>

<template>
  <Text>Pane B: {{ label }}</Text>
</template>
