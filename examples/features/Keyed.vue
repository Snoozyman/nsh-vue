<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref } from "vue";
import Ticker from "./Ticker.vue";

const generation = ref(0);
const label = ref(0);
</script>

<template>
  <View class="gap-1">
    <Ticker :key="generation" :run="generation" />
    <Text :key="generation">Restarts: {{ generation }}, label {{ label }}</Text>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="generation++"><Text>Restart</Text></Button>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="label++"><Text>Change label</Text></Button>
  </View>
</template>
