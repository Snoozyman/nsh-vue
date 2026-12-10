<script setup lang="ts">
import { Text, View } from "nsh";
import { inject, provide } from "vue";
import { tabsKey } from "./keys";

// A component that provides a key still reads its ancestors' for it.
const outer = inject(tabsKey, "none");
provide(tabsKey, "Tabs");
</script>

<template>
  <View class="gap-1">
    <Text>Tabs parent: {{ outer }}</Text>
    <slot />
  </View>
</template>
