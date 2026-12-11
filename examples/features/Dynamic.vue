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
    <Button @press="label = 'world'"><Text>Relabel</Text></Button>
    <Button @press="current = current === PaneA ? PaneB : PaneA"><Text>Switch</Text></Button>
    <Button @press="current = null"><Text>Clear</Text></Button>
  </View>
</template>
