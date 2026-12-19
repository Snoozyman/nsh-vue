<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref } from "vue";

const count = ref(0);
const step = ref(0);
const selected = ref(1);
const rows = [1, 2, 3];
</script>

<template>
  <View class="gap-1">
    <Text v-once>Start: {{ count }}</Text>
    <Text>Now: {{ count }}</Text>
    <Text v-memo="[step]">Memo: {{ count }}</Text>
    <Text v-for="r in rows" :key="r" v-memo="[r === selected]">Row {{ r }}{{ r === selected ? " picked" : "" }} at {{ count }}</Text>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="count++"><Text>Count</Text></Button>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="step++"><Text>Step</Text></Button>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="selected = 2"><Text>Pick two</Text></Button>
  </View>
</template>
