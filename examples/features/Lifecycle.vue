<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { defineAsyncComponent, onBeforeMount, onBeforeUpdate, onMounted, ref } from "vue";
import ModelSwitch from "./ModelSwitch.vue";
import { lifecycle } from "./probe";

// Loaded the first time it shows, from its own module.
const LateCard = defineAsyncComponent(() => import("./LateCard.vue"));

const count = ref(0);
const late = ref(false);
const lit = ref(false);
const heard = (what: string) => (lifecycle.value = [...lifecycle.value, what]);
onBeforeMount(() => heard(`before mount at ${count.value}`));
onMounted(() => heard("mounted"));
onBeforeUpdate(() => heard(`before update at ${count.value}`));
</script>

<template>
  <View class="gap-2">
    <Text>Lifecycle count: {{ count }}</Text>
    <View class="flex-row flex-wrap gap-2">
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="count++"><Text>Count in lifecycle</Text></Button>
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="late = true"><Text>Load the late card</Text></Button>
      <ModelSwitch v-model:on="lit" />
    </View>
    <LateCard v-if="late" label="loaded" />
    <Text>Lit: {{ lit ? "yes" : "no" }}</Text>
  </View>
</template>
