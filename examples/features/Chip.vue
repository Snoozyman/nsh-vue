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
  <View class="self-start rounded-full border border-border px-3 py-1">
    <Text>Chip {{ label }} takes {{ passed }}</Text>
  </View>
</template>
