<script setup lang="ts">
import { Text } from "nsh";
import { Tab as BaseTab } from "nsh/base";
import { computed, inject } from "vue";
import { tabsKey } from "./keys";

const props = defineProps<{ title: string }>();
const tabs = inject(tabsKey, null);
// The first tab to join is selected.
if (tabs && !tabs.selected.value) tabs.select(props.title);
const selected = computed(() => tabs?.selected.value === props.title);
const select = () => tabs?.select(props.title);
</script>

<template>
  <BaseTab v-if="tabs" :selected="selected" class="px-3 py-2" @press="select">
    <Text :class="selected ? 'text-foreground font-medium' : 'text-muted-foreground'">{{ title }}</Text>
  </BaseTab>
  <Text v-else class="text-sm text-muted-foreground">{{ title }}: a Tab outside any Tabs, with no list to join</Text>
</template>
