<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { onMounted, ref } from "vue";

const { run, tap = "Tap ticker" } = defineProps<{ run: number; tap?: string }>();
const taps = ref(0);
const made = ref(false);
onMounted(() => (made.value = true));
</script>

<!-- Its own state: a new :key makes it again, with taps back at 0. -->
<template>
  <View class="gap-1">
    <Text>Run {{ run }}: {{ taps }} taps{{ made ? "" : " (making)" }}</Text>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="taps++"><Text>{{ tap }}</Text></Button>
  </View>
</template>
