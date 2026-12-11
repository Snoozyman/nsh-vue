<script setup lang="ts">
import { Text, View } from "nsh";
import { computed, useAttrs } from "vue";

interface Props {
  label: string;
}
defineProps<Props>();
const attrs = useAttrs();
const passed = computed(() => Object.keys(attrs).sort().join(" "));
</script>

<template>
  <View class="rounded-(--radius) p-2">
    <Text>Chip {{ label }} takes {{ passed }}</Text>
  </View>
</template>
