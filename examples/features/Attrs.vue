<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref } from "vue";
import Chip from "./Chip.vue";

const shown = ref(true);
const presses = ref(0);
</script>

<template>
  <View class="gap-1">
    <Chip v-show="shown" label="one" testID="chip" class="bg-muted" @press="presses++" />
    <Text>Chip presses: {{ presses }}</Text>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="shown = !shown"><Text>Toggle chip</Text></Button>
  </View>
</template>
