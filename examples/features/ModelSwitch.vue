<script setup lang="ts">
import { Text } from "nsh";
import { Button } from "nsh/base";
import { useModel } from "vue";

const props = defineProps<{ on?: boolean; onUpdateOn?: (on: boolean) => void }>();
// defineModel's ref, from the props: it writes back through `v-model:on`.
const on = useModel(props, "on");
</script>

<template>
  <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="on = !on"><Text>Switch {{ on ? "on" : "off" }}</Text></Button>
</template>
