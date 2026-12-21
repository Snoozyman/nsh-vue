<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref } from "vue";

const once = ref(0);
const shifted = ref(0);
const keys = ref("");
const clicks = ref("");
</script>

<template>
  <View class="gap-1" focusable @keydown.ctrl.enter="keys += 'C'" @key-down.esc.exact="keys += 'E'">
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press.once="once++"><Text>Once</Text></Button>
    <Text>Once: {{ once }}</Text>
    <View @press.shift="shifted++"><Text>Shifted</Text></View>
    <Text>Shifted: {{ shifted }}</Text>
    <Text>Keys: {{ keys }}</Text>
    <View class="self-start rounded-md border border-border px-3 py-1.5" @press.right="clicks += 'R'" @press.middle="clicks += 'M'" @press.left="clicks += 'L'"><Text>Click with any button</Text></View>
    <Text>Clicks: {{ clicks }}</Text>
  </View>
</template>
