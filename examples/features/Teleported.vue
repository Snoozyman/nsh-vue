<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref } from "vue";

const inPlace = ref(true);
</script>

<template>
  <View class="gap-1">
    <Teleport to="body" :disabled="inPlace">
      <Text testID="toast" class="rounded-md bg-popover px-3 py-2 text-popover-foreground shadow-md">A toast above the page</Text>
    </Teleport>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="inPlace = !inPlace"><Text>{{ inPlace ? "Teleport to body" : "Keep in place" }}</Text></Button>
  </View>
</template>
