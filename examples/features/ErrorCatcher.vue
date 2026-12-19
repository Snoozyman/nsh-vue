<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { onErrorCaptured, ref } from "vue";

const error = ref<Error | null>(null);
onErrorCaptured((err) => {
  error.value = err as Error;
  return false;
});
</script>

<template>
  <slot v-if="!error" />
  <View v-else class="gap-1">
    <Text>Caught: {{ error?.message }}</Text>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="error = null"><Text>Try again</Text></Button>
  </View>
</template>
