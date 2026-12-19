<script setup lang="ts">
import { Text } from "nsh";
import { Button } from "nsh/base";
import { onMounted } from "vue";

const props = defineProps<{ label: number }>();
// Reads of the prop that show nothing: no update of the parent's.
let last = 0;
onMounted(() => {
  last = props.label;
});
function read() {
  last = props.label;
}
</script>

<template>
  <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="read"><Text>Read the label</Text></Button>
</template>
