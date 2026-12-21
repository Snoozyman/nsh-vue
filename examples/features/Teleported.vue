<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref } from "vue";

const inPlace = ref(true);
const noted = ref(false);
</script>

<template>
  <View class="gap-1">
    <Teleport to="body" :disabled="inPlace">
      <Text testID="toast" class="rounded-md bg-popover px-3 py-2 text-popover-foreground shadow-md">A toast above the page</Text>
    </Teleport>
    <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="inPlace = !inPlace"><Text>{{ inPlace ? "Teleport to body" : "Keep in place" }}</Text></Button>
    <View class="flex-row gap-2">
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="noted = !noted"><Text>{{ noted ? "Take the note back" : "Send a note" }}</Text></Button>
      <Teleport v-if="noted" to="#notes">
        <Text testID="sent-note" class="text-sm">A note from the button row</Text>
      </Teleport>
    </View>
    <View id="notes" class="gap-1 rounded-md border border-border p-2">
      <Text class="text-sm text-muted-foreground">Notes:</Text>
    </View>
  </View>
</template>
