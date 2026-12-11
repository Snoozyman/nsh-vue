<script setup lang="ts">
import { ErrorBoundary, Text, View } from "nsh";
import { Button } from "nsh/base";
import { ref } from "vue";
import Broken from "./Broken.vue";
import ErrorCatcher from "./ErrorCatcher.vue";
import ErrorLogger from "./ErrorLogger.vue";
import Passer from "./Passer.vue";
import { seen } from "./probe";

const breakAt = ref("");
const madeBroken = ref(false);
const unstopped = ref(false);
</script>

<template>
  <View class="gap-1">
    <ErrorCatcher>
      <ErrorLogger><Broken :when="breakAt" /></ErrorLogger>
    </ErrorCatcher>
    <Button @press="breakAt = breakAt ? '' : 'render'"><Text>Break in render</Text></Button>
    <ErrorCatcher>
      <Broken v-if="madeBroken" when="setup" />
    </ErrorCatcher>
    <Button @press="madeBroken = true"><Text>Break in setup</Text></Button>
    <ErrorBoundary>
      <template #fallback><Text>The app caught it</Text></template>
      <ErrorLogger><Passer><Broken v-if="unstopped" when="setup" /></Passer></ErrorLogger>
    </ErrorBoundary>
    <Button @press="unstopped = true"><Text>Break past the hooks</Text></Button>
    <Text>Seen on the way: {{ seen }}</Text>
  </View>
</template>
