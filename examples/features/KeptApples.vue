<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { onActivated, onDeactivated, ref } from "vue";
import { activations } from "./probe";

// Its own state, which <KeepAlive> keeps while the other pane shows.
const count = ref(0);
onActivated(() => activations.value = [...activations.value, "Apples on"]);
onDeactivated(() => activations.value = [...activations.value, "Apples off"]);
</script>

<template>
  <View class="flex-row items-center gap-2 rounded-md bg-muted p-3">
    <Text>Apples: {{ count }}</Text>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="count++"><Text>Add to Apples</Text></Button>
  </View>
</template>
