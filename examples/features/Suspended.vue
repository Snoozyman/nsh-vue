<script setup lang="ts">
import { Text, View } from "nsh";
import { Button } from "nsh/base";
import { provide, ref } from "vue";
import SlowGreeting from "./SlowGreeting.vue";
import SlowPair from "./SlowPair.vue";

provide("suspense-where", "the suspense demo");
const shown = ref(false);
const events = ref<string[]>([]);
const heard = (what: string) => (events.value = [...events.value, what]);
const syncEvents = ref<string[]>([]);
</script>

<template>
  <View class="gap-2">
    <Button v-if="!shown" class="self-start rounded-md bg-secondary px-3 py-1.5 text-secondary-foreground active:opacity-70" @press="shown = true"><Text>Load the greetings</Text></Button>
    <Suspense v-else @pending="heard('pending')" @fallback="heard('fallback')" @resolve="heard('resolve')">
      <View class="gap-1">
        <SlowGreeting name="Ada" />
        <SlowGreeting name="Grace" :delay="600" />
        <SlowPair />
      </View>
      <template #fallback>
        <Text class="text-muted-foreground">Loading greetings…</Text>
      </template>
    </Suspense>
    <Text>Suspense events: {{ events.join(", ") || "none" }}</Text>
    <Suspense @pending="syncEvents.push('pending')" @fallback="syncEvents.push('fallback')" @resolve="syncEvents.push('resolve')">
      <Text>Ready at once</Text>
      <template #fallback><Text>Never shown</Text></template>
    </Suspense>
    <Text>Sync suspense: {{ syncEvents.join(", ") }}</Text>
  </View>
</template>
