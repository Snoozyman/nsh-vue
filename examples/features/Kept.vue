<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { computed, shallowRef } from "vue";
import KeptApples from "./KeptApples.vue";
import KeptPears from "./KeptPears.vue";
import { activations } from "./probe";

// What a test passes on to <KeepAlive> (App.test.ts).
defineProps<{ include?: string; exclude?: string; max?: number }>();
const current = shallowRef(KeptApples);
const heard = computed(() => activations.value.join(", ") || "none");
</script>

<template>
  <View class="gap-2">
    <View class="flex-row flex-wrap gap-2">
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="current = KeptApples"><Text>Show apples</Text></Button>
      <Button class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="current = KeptPears"><Text>Show pears</Text></Button>
    </View>
    <KeepAlive :include="include" :exclude="exclude" :max="max">
      <component :is="current" />
    </KeepAlive>
    <Text class="text-sm text-muted-foreground">Activations: {{ heard }}</Text>
  </View>
</template>
