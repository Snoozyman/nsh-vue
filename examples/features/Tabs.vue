<script setup lang="ts">
import { Text, View } from "nsh";
import { Tabs as TabList } from "nsh/base";
import { inject, provide, ref } from "vue";
import { tabsKey } from "./keys";

defineProps<{ label: string }>();
// A component that provides a key still reads its ancestors' for it.
const outer = inject(tabsKey, null);
const selected = ref("");
provide(tabsKey, { selected, select: (title: string) => (selected.value = title) });
</script>

<!-- NSH's tab list holds no state: each Tab injects which one is selected from here. -->
<template>
  <View class="gap-2">
    <TabList
      :accessibilityLabel="label"
      orientation="horizontal"
      class="flex-row border-b border-border"
      indicatorClass="bottom-0 h-[2px] bg-primary"
    >
      <slot />
    </TabList>
    <View class="rounded-md bg-muted p-3">
      <Text>{{ selected }}'s panel</Text>
    </View>
    <Text class="text-sm text-muted-foreground">Tabs parent: {{ outer ? "another Tabs" : "none" }}</Text>
  </View>
</template>
