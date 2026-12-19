<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref, shallowRef } from "vue";
import PaneA from "./PaneA.vue";
import PaneB from "./PaneB.vue";
import { panes } from "./probe";

const current = shallowRef<typeof PaneA | typeof PaneB | null>(PaneA);
const label = ref("hello");
</script>

<template>
  <View class="gap-1">
    <component :is="current" :label="label" />
    <component is="PaneB" label="static" />
    <Text>Panes made: {{ panes }}</Text>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="label = 'world'"><Text>Relabel</Text></Button>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="current = current === PaneA ? PaneB : PaneA"><Text>Switch</Text></Button>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="current = null"><Text>Clear</Text></Button>
  </View>
</template>
